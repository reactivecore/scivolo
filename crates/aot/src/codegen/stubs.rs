//! Functions the codegen writes without NIR: generated helpers, exported hooks and the test entry
//! wrapper.

use super::{Decls, thread_state};
use crate::R;
use crate::reach::Reach;
use cranelift_codegen::Context;
use cranelift_codegen::ir::{AbiParam, InstBuilder, Signature, Value, types};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{FuncId, Linkage, Module};
use cranelift_object::ObjectModule;
use nir::GlobalId;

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

/// Reaches the extern function C name `name` of module `owner`, which is defined under that
/// name, as Scala Native's `Generate.depends` keeps the runtime's hooks C calls.
pub fn export_extern(
    module: &mut ObjectModule,
    reach: &mut Reach,
    decls: &mut Decls,
    owner: &str,
    name: &str,
) -> R<()> {
    let g = extern_member(reach, owner, name);
    decls.func(module, reach, g).map(drop)
}

/// The extern member C name `name` of module `owner`.
fn extern_member(reach: &mut Reach, owner: &str, name: &str) -> GlobalId {
    let owner = reach.world.top(owner);
    reach.world.member(owner, &format!("C{}{name}", name.len()))
}

/// Reaches the extern function C name `name` of module `owner` and exports a function named
/// `exported` that calls it.
pub fn export_extern_as(
    module: &mut ObjectModule,
    reach: &mut Reach,
    decls: &mut Decls,
    owner: &str,
    name: &str,
    exported: &str,
) -> R<()> {
    let g = extern_member(reach, owner, name);
    let target = decls.func(module, reach, g)?;
    let sig = module.declarations().get_function_decl(target).signature.clone();
    let id = module.declare_function(exported, Linkage::Export, &sig).map_err(|e| e.to_string())?;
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

/// `scivolo_entry(n: i32) -> i32`, which calls `target`.
pub fn entry_wrapper(module: &mut ObjectModule, decls: &mut Decls, target: FuncId) -> R<()> {
    let mut sig = Signature::new(decls.call_conv);
    sig.params.push(AbiParam::new(types::I32));
    sig.returns.push(AbiParam::new(types::I32));
    let id = module.declare_function("scivolo_entry", Linkage::Export, &sig).map_err(|e| e.to_string())?;
    thread_state::define_c_entry(module, decls, id, target, thread_state::Scope::Plain)
}
