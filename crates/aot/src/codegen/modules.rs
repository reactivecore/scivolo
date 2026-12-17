// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/codegen/Generate.scala
//! Module load functions, which return a module's instance and construct it on first use, and
//! the slots holding the instances: `scivolo_aot_modules`, `scivolo_aot_modules_count` of them.

use super::{Decls, RUNTIME, stubs};
use crate::R;
use crate::classes::ClassId;
use crate::reach::Reach;
use cranelift_codegen::Context;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{AbiParam, InstBuilder, MemFlagsData, Signature, Value};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{DataDescription, FuncId, Linkage, Module};
use cranelift_object::ObjectModule;

/// The C name of the extern function of `RUNTIME` with which `module_load.c` runs a constructor.
const INITIALIZE: &str = "scalanative_initializeModule";
/// The C name of the extern function of `RUNTIME` with which `module_load.c` awaits a constructor
/// another thread runs; `c/module_wait.c` defines it.
pub const AWAIT: &str = "scalanative_awaitForInitialization";
/// The name under which `AWAIT` of `RUNTIME` is exported, for `c/module_wait.c`.
const AWAIT_EXPORTED: &str = "scivolo_aot_await_module";
/// The C names of the extern functions of `RUNTIME` with which `module_load.c` runs and awaits a
/// constructor.
pub const INIT_HOOKS: [&str; 2] = [INITIALIZE, AWAIT];
/// The constructor `module_load.c` calls for a module without one.
const NO_CONSTRUCTOR: &str = "scivolo_aot_module_no_constructor";
/// The class of virtual threads, which `c/module_wait.c` tells apart.
const VIRTUAL_THREAD: &str = "java.lang.VirtualThread";
/// The data that holds the metadata of `VIRTUAL_THREAD`, or 0 in a program without virtual threads.
const VIRTUAL_THREAD_CLASS: &str = "scivolo_aot_virtual_thread_class";

/// Reaches the functions with which `module_load.c` constructs a module and awaits its
/// construction on another thread (multithreading): the first is defined under its C name, the
/// second exported as `AWAIT_EXPORTED`, which `c/module_wait.c` calls for a platform thread.
pub fn export_init_hooks(module: &mut ObjectModule, reach: &mut Reach, decls: &mut Decls) -> R<()> {
    stubs::export_extern(module, reach, decls, RUNTIME, INITIALIZE)?;
    stubs::export_extern_as(module, reach, decls, RUNTIME, AWAIT, AWAIT_EXPORTED)
}

/// Defines the load function of each module and the slots; with multithreading the load
/// constructs through `module_load.c`, so that one thread constructs a module and the others
/// wait for it.
pub fn define_loads(module: &mut ObjectModule, reach: &mut Reach, decls: &mut Decls) -> R<()> {
    let mut ctx = Context::new();
    let mut fb = FunctionBuilderContext::new();
    for slot in 0..reach.modules.len() {
        let cls = reach.modules[slot];
        let load = decls.module_load(module, reach, cls)?;
        ctx.func.signature = module.declarations().get_function_decl(load).signature.clone();
        let mut b = FunctionBuilder::new(&mut ctx.func, &mut fb);
        let entry = b.create_block();
        b.switch_to_block(entry);
        let slots = module.declare_data_in_func(decls.module_slots, b.func);
        let slots = b.ins().symbol_value(decls.ptr, slots);
        let offset = 8 * slot as i32;
        let instance = match decls.concurrent {
            true => {
                let slot = b.ins().iadd_imm_s(slots, offset as i64);
                synchronized_load(&mut b, module, reach, decls, cls, slot)?
            }
            false => single_threaded_load(&mut b, module, reach, decls, cls, (slots, offset))?,
        };
        b.ins().return_(&[instance]);
        b.seal_all_blocks();
        b.finalize(module.target_config());
        module.define_function(load, &mut ctx).map_err(|e| format!("{e:?}"))?;
        module.clear_context(&mut ctx);
    }
    if decls.concurrent {
        define_virtual_thread_class(module, reach, decls)?;
    }
    define_slots(module, reach, decls)
}

/// Defines `VIRTUAL_THREAD_CLASS`, which holds the metadata of `VIRTUAL_THREAD` if the program
/// creates one, else 0.
fn define_virtual_thread_class(module: &mut ObjectModule, reach: &mut Reach, decls: &mut Decls) -> R<()> {
    let name = reach.world.top(VIRTUAL_THREAD);
    let mut desc = DataDescription::new();
    desc.set_align(8);
    desc.define(Box::new([0; 8]));
    if let Some(cls) = reach.classes.find(name).filter(|&cls| reach.is_allocated(cls)) {
        let rtti = decls.rtti(module, reach, cls)?;
        let rtti = module.declare_data_in_data(rtti, &mut desc);
        desc.write_data_addr(0, rtti, 0);
    }
    let id =
        module.declare_data(VIRTUAL_THREAD_CLASS, Linkage::Export, true, false).map_err(|e| e.to_string())?;
    module.define_data(id, &desc).map_err(|e| e.to_string())
}

/// Loads the instance of `cls` from its slot at `offset` of `slots`; if null, allocates it,
/// stores it and runs the constructor, as Scala Native's `Generate.genModuleLoad` without
/// multithreading.
fn single_threaded_load(
    b: &mut FunctionBuilder,
    module: &mut ObjectModule,
    reach: &mut Reach,
    decls: &mut Decls,
    cls: ClassId,
    (slots, offset): (Value, i32),
) -> R<Value> {
    let ptr = decls.ptr;
    let alloc = decls.import(module, "scivolo_aot_alloc", &[ptr, ptr], Some(ptr))?;
    let ctor = reach.constructor(cls).map(|c| decls.func(module, reach, c)).transpose()?;
    let rtti = decls.rtti(module, reach, cls)?;
    let (init, done) = (b.create_block(), b.create_block());
    b.append_block_param(done, ptr);
    let instance = b.ins().load(ptr, MemFlagsData::new(), slots, offset);
    b.ins().brif(instance, done, &[instance.into()], init, &[]);

    b.switch_to_block(init);
    let rtti = module.declare_data_in_func(rtti, b.func);
    let rtti = b.ins().symbol_value(ptr, rtti);
    let size = b.ins().iconst(ptr, reach.classes.get(cls).size as i64);
    let alloc = module.declare_func_in_func(alloc, b.func);
    let call = b.ins().call(alloc, &[rtti, size]);
    let instance = b.inst_results(call)[0];
    b.ins().store(MemFlagsData::new(), instance, slots, offset);
    if let Some(ctor) = ctor {
        let ctor = module.declare_func_in_func(ctor, b.func);
        b.ins().call(ctor, &[instance]);
    }
    b.ins().jump(done, &[instance.into()]);

    b.switch_to_block(done);
    Ok(b.block_params(done)[0])
}

/// Loads the instance of `cls` from `slot` with acquire order and returns it if it is not null,
/// not a construction in progress (tag bit 0 set) and of class `cls`; else calls
/// `__scalanative_loadModule`, which constructs it or waits for the thread that does. Ports the
/// multithreaded load of Scala Native's `Generate.genModuleLoad`; an exception of the constructor
/// stays in the thread's state for the caller.
fn synchronized_load(
    b: &mut FunctionBuilder,
    module: &mut ObjectModule,
    reach: &mut Reach,
    decls: &mut Decls,
    cls: ClassId,
    slot: Value,
) -> R<Value> {
    let ptr = decls.ptr;
    let load = decls.import(module, "__scalanative_loadModule", &[ptr, ptr, ptr, ptr], Some(ptr))?;
    let ctor = match reach.constructor(cls) {
        Some(c) => decls.func(module, reach, c)?,
        None => no_constructor(module, decls)?,
    };
    let rtti = decls.rtti(module, reach, cls)?;
    let (tag, class, slow, done) = (b.create_block(), b.create_block(), b.create_block(), b.create_block());
    b.append_block_param(done, ptr);
    let rtti = module.declare_data_in_func(rtti, b.func);
    let rtti = b.ins().symbol_value(ptr, rtti);
    let instance = b.ins().atomic_load(ptr, MemFlagsData::new(), slot);
    b.ins().brif(instance, tag, &[], slow, &[]);

    b.switch_to_block(tag);
    let tagged = b.ins().band_imm_u(instance, 1);
    b.ins().brif(tagged, slow, &[], class, &[]);

    b.switch_to_block(class);
    let of_instance = b.ins().load(ptr, MemFlagsData::new(), instance, 0);
    let same = b.ins().icmp(IntCC::Equal, of_instance, rtti);
    b.ins().brif(same, done, &[instance.into()], slow, &[]);

    b.switch_to_block(slow);
    let size = b.ins().iconst(ptr, reach.classes.get(cls).size as i64);
    let ctor = module.declare_func_in_func(ctor, b.func);
    let ctor = b.ins().func_addr(ptr, ctor);
    let load = module.declare_func_in_func(load, b.func);
    let call = b.ins().call(load, &[slot, rtti, size, ctor]);
    let constructed = b.inst_results(call)[0];
    b.ins().jump(done, &[constructed.into()]);

    b.switch_to_block(done);
    Ok(b.block_params(done)[0])
}

/// The constructor of a module without one, which does nothing.
fn no_constructor(module: &mut ObjectModule, decls: &mut Decls) -> R<FuncId> {
    let mut sig = Signature::new(decls.call_conv);
    sig.params.push(AbiParam::new(decls.ptr));
    decls.define_generated(module, NO_CONSTRUCTOR, sig, |b, _| {
        b.ins().return_(&[]);
        Ok(())
    })
}

/// Defines the slots of the modules and their count, `scivolo_aot_modules_count`.
fn define_slots(module: &mut ObjectModule, reach: &Reach, decls: &Decls) -> R<()> {
    let count = reach.modules.len();
    let mut slots = DataDescription::new();
    slots.set_align(8);
    slots.define_zeroinit(8 * count.max(1));
    module.define_data(decls.module_slots, &slots).map_err(|e| e.to_string())?;
    let id = module
        .declare_data("scivolo_aot_modules_count", Linkage::Export, false, false)
        .map_err(|e| e.to_string())?;
    let mut desc = DataDescription::new();
    desc.set_align(8);
    desc.define(Box::new((count as u64).to_le_bytes()));
    module.define_data(id, &desc).map_err(|e| e.to_string())
}
