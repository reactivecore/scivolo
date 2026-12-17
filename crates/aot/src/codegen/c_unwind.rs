//! Exceptions thrown through C: a call of a C function that may call Scala code back runs as a
//! guarded call (`c/c_unwind.c`), to which an exception leaving that Scala code returns at once,
//! past the C frames between, as Scala Native unwinds them.

use super::Decls;
use super::body::FnBuilder;
use super::stubs;
use crate::R;
use cranelift_codegen::ir::{
    AbiParam, InstBuilder, MemFlagsData, Signature, StackSlotData, StackSlotKind, Value,
};
use cranelift_module::{FuncId, Linkage, Module};
use cranelift_object::ObjectModule;
use nir::{Attr, DefnKind, GlobalId};
use vm::World;

/// The C function that runs a guarded call.
const GUARDED_CALL: &str = "scivolo_aot_guarded_call";
/// The C function a C entry calls before the Scala code it runs.
pub const ENTER_SCALA: &str = "scivolo_aot_scala_enter";
/// The C function a C entry calls after the Scala code it runs.
pub const LEAVE_SCALA: &str = "scivolo_aot_scala_leave";
/// The owners whose extern functions are Scala Native's bindings of C libraries and its runtime,
/// which call no Scala code but through function pointers passed to them.
const LIBRARY_OWNERS: [&str; 2] = ["scala.", "java."];
/// The bytes of a parameter or result in the memory a thunk reads and writes.
const WORD: i32 = 8;

/// Whether calls of extern function `g` are guarded: those of the program's and its dependencies'
/// `@extern` objects, not of Scala Native's libraries.
pub fn guards(world: &mut World, g: GlobalId) -> bool {
    let declared = world.defn(g).is_ok_and(|d| {
        matches!(d.kind, DefnKind::Declare { .. }) && d.attrs.iter().any(|a| matches!(a, Attr::Extern { .. }))
    });
    declared && !LIBRARY_OWNERS.iter().any(|o| world.pool.top_name(g).starts_with(o))
}

impl FnBuilder<'_, '_> {
    /// Calls `f` with `args`, through a guarded call if `guarded`; its results.
    pub fn call_of(&mut self, f: FuncId, args: &[Value], guarded: bool) -> R<Vec<Value>> {
        if !guarded {
            let fref = self.module.declare_func_in_func(f, self.b.func);
            let call = self.b.ins().call(fref, args);
            return Ok(self.b.inst_results(call).to_vec());
        }
        let returns = self.module.declarations().get_function_decl(f).signature.returns.clone();
        let words = (args.len() + returns.len()).max(1) as u32;
        let slot = self.b.create_sized_stack_slot(StackSlotData::new(
            StackSlotKind::ExplicitSlot,
            words * WORD as u32,
            WORD.trailing_zeros() as u8,
        ));
        let ptr = self.decls.ptr;
        for (i, &a) in args.iter().enumerate() {
            self.b.ins().stack_store(ptr, a, slot, i as i32 * WORD);
        }

        let thunk = thunk(self.module, self.decls, f)?;
        let thunk = self.module.declare_func_in_func(thunk, self.b.func);
        let thunk = self.b.ins().func_addr(ptr, thunk);
        let env = self.b.ins().stack_addr(ptr, slot, 0);
        let call = self.decls.import(self.module, GUARDED_CALL, &[ptr, ptr], None)?;
        let call = self.module.declare_func_in_func(call, self.b.func);
        self.b.ins().call(call, &[thunk, env]);

        let at = |j: usize| (args.len() + j) as i32 * WORD;
        Ok(returns
            .iter()
            .enumerate()
            .map(|(j, r)| self.b.ins().stack_load(ptr, r.value_type, slot, at(j)))
            .collect())
    }
}

/// The thunk of C function `f`, declared and defined on first use: it calls `f` with the
/// arguments in the words its one parameter points to and writes the results into the words
/// after them.
fn thunk(module: &mut ObjectModule, decls: &mut Decls, f: FuncId) -> R<FuncId> {
    if let Some(&t) = decls.thunks.get(&f) {
        return Ok(t);
    }
    let decl = module.declarations().get_function_decl(f);
    let (name, target) = (format!("{}.guarded", decl.linkage_name(f)), decl.signature.clone());
    let mut sig = Signature::new(decls.call_conv);
    sig.params.push(AbiParam::new(decls.ptr));
    let thunk = module.declare_function(&name, Linkage::Local, &sig).map_err(|e| e.to_string())?;
    stubs::define_function(module, thunk, sig, |b, module, params| {
        let env = params[0];
        let flags = MemFlagsData::new();
        let args: Vec<Value> = target
            .params
            .iter()
            .enumerate()
            .map(|(i, p)| b.ins().load(p.value_type, flags, env, i as i32 * WORD))
            .collect();
        let callee = module.declare_func_in_func(f, b.func);
        let call = b.ins().call(callee, &args);
        let results = b.inst_results(call).to_vec();
        for (j, r) in results.into_iter().enumerate() {
            b.ins().store(flags, r, env, (args.len() + j) as i32 * WORD);
        }
        b.ins().return_(&[]);
        Ok(())
    })?;
    decls.thunks.insert(f, thunk);
    Ok(thunk)
}
