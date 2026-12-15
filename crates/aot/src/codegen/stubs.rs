//! Functions the codegen writes without NIR: generated helpers, the test entry wrapper and the
//! body of a function that cannot be compiled.

use super::{Decls, thread_state};
use crate::R;
use crate::blob::Blob;
use crate::reach::Reach;
use cranelift_codegen::Context;
use cranelift_codegen::ir::{AbiParam, InstBuilder, Signature, TrapCode, Value, types};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{DataId, FuncId, Linkage, Module};
use cranelift_object::ObjectModule;

impl Decls {
    /// Local function `name` with signature `sig`, whose body `body` writes into its entry block
    /// on first use.
    pub fn define_generated(
        &mut self,
        module: &mut ObjectModule,
        name: &str,
        sig: Signature,
        body: impl FnOnce(&mut FunctionBuilder, &mut ObjectModule) -> R<()>,
    ) -> R<FuncId> {
        let id = module.declare_function(name, Linkage::Local, &sig).map_err(|e| e.to_string())?;
        if self.generated.insert(name.to_owned()) {
            define_function(module, id, sig, |b, module, _| body(b, module))?;
        }
        Ok(id)
    }
}

/// Defines function `id` with signature `sig`, whose body `body` writes into its entry block,
/// given its arguments.
pub fn define_function(
    module: &mut ObjectModule,
    id: FuncId,
    sig: Signature,
    body: impl FnOnce(&mut FunctionBuilder, &mut ObjectModule, &[Value]) -> R<()>,
) -> R<()> {
    let mut ctx = Context::new();
    ctx.func.signature = sig;
    let mut fb = FunctionBuilderContext::new();
    let mut b = FunctionBuilder::new(&mut ctx.func, &mut fb);
    let block = b.create_block();
    b.append_block_params_for_function_params(block);
    b.switch_to_block(block);
    let args = b.block_params(block).to_vec();
    body(&mut b, module, &args)?;
    b.seal_all_blocks();
    b.finalize(module.target_config());
    let defined = module.define_function(id, &mut ctx);
    defined.map_err(|e| format!("{}: {e:?}", module.declarations().get_function_decl(id).linkage_name(id)))
}

/// Reaches the extern function C name `name` of module `owner` and exports a function of that
/// name that calls it, as Scala Native's `Generate.depends` keeps the runtime's hooks C calls.
pub fn export_extern(
    module: &mut ObjectModule,
    reach: &mut Reach,
    decls: &mut Decls,
    owner: &str,
    name: &str,
) -> R<()> {
    let owner = reach.world.top(owner);
    let g = reach.world.member(owner, &format!("C{}{name}", name.len()));
    let target = decls.func(module, reach, g)?;
    let sig = module.declarations().get_function_decl(target).signature.clone();
    let id = module.declare_function(name, Linkage::Export, &sig).map_err(|e| e.to_string())?;
    define_function(module, id, sig, |b, module, args| {
        let target = module.declare_func_in_func(target, b.func);
        let call = b.ins().call(target, args);
        let results = b.inst_results(call).to_vec();
        b.ins().return_(&results);
        Ok(())
    })
}

/// The prefix of the C functions of Scala Native's continuations (`delimcc`).
pub const CONTINUATIONS: &str = "scalanative_continuation_";

/// The prefix of the C functions of multi-shot continuations, which executables do not have.
const MULTI_SHOT: &str = "scalanative_continuation_multishot_";

/// Whether C function `name` is one of continuations the C runtime lacks: any without
/// `one_shot` (the archive of `--no-multithreading`), else the multi-shot ones.
pub fn is_unsupported_continuation(name: &str, one_shot: bool) -> bool {
    name.starts_with(if one_shot { MULTI_SHOT } else { CONTINUATIONS })
}

/// The class whose static methods Scala Native's linker reports as unsupported features.
const UNSUPPORTED_FEATURE: &str = "scala.scalanative.runtime.UnsupportedFeature";

/// The methods of `UnsupportedFeature` with the stub each calls and the feature it names.
const FEATURES: [(&str, &str, &str); 3] = [
    ("threads", "UnsupportedFeature.threads", "threads"),
    ("virtualThreads", "UnsupportedFeature.virtualThreads", "virtual threads"),
    ("continuations", "UnsupportedFeature.continuations", "continuations"),
];

/// Names the stub and the feature of method `g` of `UnsupportedFeature`, which code that needs
/// a feature executables lack calls (`if !isContinuationsSupported then UnsupportedFeature.continuations()`).
pub fn unsupported_feature(pool: &nir::Pool, g: nir::GlobalId) -> Option<(&'static str, &'static str)> {
    if pool.top_name(g) != UNSUPPORTED_FEATURE {
        return None;
    }
    let method = pool.member_sig(g).and_then(vm::method_name)?;
    FEATURES.iter().find(|f| f.0 == method).map(|&(_, stub, feature)| (stub, feature))
}

impl Decls {
    /// Local function `name` with signature `sig` that reports `name` as unsupported `feature`
    /// and stops the program.
    pub fn unsupported(
        &mut self,
        module: &mut ObjectModule,
        name: &str,
        sig: Signature,
        feature: &str,
    ) -> R<FuncId> {
        let report = self.import(module, "scivolo_aot_missing", &[self.ptr], None)?;
        let ptr = self.ptr;
        self.define_generated(module, name, sig, |b, module| {
            let text = format!("{name}: {feature} are not supported in executables");
            let text = message(module, &format!("scivolo_aot_missing.{name}"), &text)?;
            report_and_stop(b, module, ptr, text, report);
            Ok(())
        })
    }
}

/// A body for the function in `ctx` that reports `message` and stops the program.
pub fn missing(
    module: &mut ObjectModule,
    decls: &mut Decls,
    (ctx, fb): (&mut Context, &mut FunctionBuilderContext),
    message_text: &str,
) -> R<()> {
    let sig = ctx.func.signature.clone();
    ctx.clear();
    *fb = FunctionBuilderContext::new();
    ctx.func.signature = sig;
    decls.anon += 1;
    let text = message(module, &format!("scivolo_aot_missing.{}", decls.anon), message_text)?;
    let report = decls.import(module, "scivolo_aot_missing", &[decls.ptr], None)?;
    let mut b = FunctionBuilder::new(&mut ctx.func, fb);
    let block = b.create_block();
    b.append_block_params_for_function_params(block);
    b.switch_to_block(block);
    report_and_stop(&mut b, module, decls.ptr, text, report);
    b.seal_all_blocks();
    b.finalize(module.target_config());
    Ok(())
}

/// Local data `name` holding `text` as a C string.
fn message(module: &mut ObjectModule, name: &str, text: &str) -> R<DataId> {
    let id = module.declare_data(name, Linkage::Local, false, false).map_err(|e| e.to_string())?;
    let bytes: Vec<u8> = text.bytes().chain([0]).collect();
    Blob { bytes, ..Default::default() }.define(module, id)?;
    Ok(id)
}

/// Calls `report` with C string `text` and traps.
fn report_and_stop(
    b: &mut FunctionBuilder,
    module: &mut ObjectModule,
    ptr: types::Type,
    text: DataId,
    report: FuncId,
) {
    let gv = module.declare_data_in_func(text, b.func);
    let text = b.ins().symbol_value(ptr, gv);
    let report = module.declare_func_in_func(report, b.func);
    b.ins().call(report, &[text]);
    b.ins().trap(TrapCode::unwrap_user(3));
}

/// `scivolo_entry(n: i32) -> i32`, which calls `target`.
pub fn entry_wrapper(module: &mut ObjectModule, decls: &mut Decls, target: FuncId) -> R<()> {
    let mut sig = Signature::new(decls.call_conv);
    sig.params.push(AbiParam::new(types::I32));
    sig.returns.push(AbiParam::new(types::I32));
    let id = module.declare_function("scivolo_entry", Linkage::Export, &sig).map_err(|e| e.to_string())?;
    thread_state::define_c_entry(module, decls, id, target, thread_state::Scope::Plain)
}
