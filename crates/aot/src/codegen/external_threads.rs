// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/codegen/ExternalThreadEntry.scala
//! Calls from C into Scala code with multithreading: which extern functions enter a managed
//! scope, and the hooks with which Scala Native's `externalThreads.c` gives a thread C created
//! its `Thread`.

use super::{Decls, c_names, modules, stubs};
use crate::R;
use crate::reach::Reach;
use cranelift_object::ObjectModule;
use nir::{GlobalId, Pool};

/// The module whose extern functions `HOOKS` are.
const THREAD_MODULE: &str = "java.lang.Thread$";
/// The C names of the extern functions that adopt and release a thread C created.
pub const HOOKS: [&str; 2] = ["scalanative_externalThread_adopt", "scalanative_externalThread_release"];
/// The owners whose extern functions run in the scope of their caller: the collector's, the
/// threads' and the continuations' entries.
const RUNTIME_OWNERS: [&str; 2] = ["scala.scalanative.runtime.", "java.lang.ref.ReferenceRegistry$"];

/// Whether extern function `g` runs in a managed scope when C calls it, as Scala Native's
/// `ExternalThreadEntry.shouldGuard`: all but `HOOKS` and those of `RUNTIME_OWNERS`. Unlike
/// there, also the hooks with which `module_load.c` constructs a module and waits for it
/// (`modules::INIT_HOOKS`): a virtual thread in them is pinned to its carrier, whose thread-local
/// state holds the construction, and its carrier waits for it.
pub fn guarded(pool: &Pool, g: GlobalId) -> bool {
    let top = pool.top_name(g);
    let name = c_names::extern_name(pool, g);
    if name.as_deref().is_some_and(|n| modules::INIT_HOOKS.contains(&n)) {
        return true;
    }
    let hook = top == THREAD_MODULE && name.is_some_and(|n| HOOKS.contains(&n.as_str()));
    !hook && !RUNTIME_OWNERS.iter().any(|owner| top.starts_with(owner))
}

/// Reaches `HOOKS`, defined under their C names, which `externalThreads.c` calls, as Scala
/// Native's `Generate.depends` keeps them.
pub fn export_hooks(module: &mut ObjectModule, reach: &mut Reach, decls: &mut Decls) -> R<()> {
    HOOKS.iter().try_for_each(|name| stubs::export_extern(module, reach, decls, THREAD_MODULE, name))
}
