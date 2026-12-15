// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/codegen/ExternalThreadEntry.scala
//! Calls from C into Scala code with `--multithreading`: which extern functions enter a managed
//! scope, and the hooks with which Scala Native's `externalThreads.c` gives a thread C created
//! its `Thread`.

use super::{Decls, decls, stubs};
use crate::R;
use crate::reach::Reach;
use cranelift_codegen::ir::InstBuilder;
use cranelift_module::{Linkage, Module};
use cranelift_object::ObjectModule;
use nir::{GlobalId, Pool};

/// The module whose extern functions `HOOKS` are.
const THREAD_MODULE: &str = "java.lang.Thread$";
/// The C names of the extern functions that adopt and release a thread C created.
const HOOKS: [&str; 2] = ["scalanative_externalThread_adopt", "scalanative_externalThread_release"];
/// The owners whose extern functions are runtime hooks: the collector's, the threads' and the
/// continuations' entries, which run in the scope of their caller.
const RUNTIME_OWNERS: [&str; 2] = ["scala.scalanative.runtime.", "java.lang.ref.ReferenceRegistry$"];

/// Whether extern function `g` runs in a managed scope when C calls it, as Scala Native's
/// `ExternalThreadEntry.shouldGuard`: all but `HOOKS` and those of `RUNTIME_OWNERS`.
pub fn guarded(pool: &Pool, g: GlobalId) -> bool {
    let top = pool.top_name(g);
    let hook =
        top == THREAD_MODULE && decls::extern_name(pool, g).is_some_and(|n| HOOKS.contains(&n.as_str()));
    !hook && !RUNTIME_OWNERS.iter().any(|owner| top.starts_with(owner))
}

/// Reaches `HOOKS` and exports each under its C name, which `externalThreads.c` calls, as
/// Scala Native's `Generate.depends` keeps them.
pub fn export_hooks(module: &mut ObjectModule, reach: &mut Reach, decls: &mut Decls) -> R<()> {
    let owner = reach.world.top(THREAD_MODULE);
    for name in HOOKS {
        let g = reach.world.member(owner, &format!("C{}{name}", name.len()));
        let target = decls.func(module, reach, g)?;
        let sig = module.declarations().get_function_decl(target).signature.clone();
        let id = module.declare_function(name, Linkage::Export, &sig).map_err(|e| e.to_string())?;
        stubs::define_function(module, id, sig, |b, module, args| {
            let target = module.declare_func_in_func(target, b.func);
            let call = b.ins().call(target, args);
            let results = b.inst_results(call).to_vec();
            b.ins().return_(&results);
            Ok(())
        })?;
    }
    Ok(())
}
