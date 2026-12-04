// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/config/Feature.scala
//   compiler/src/dotty/tools/dotc/core/Definitions.scala

use rustc_hash::FxHashSet;
use tasty::{SymbolId, Universe};

/// The capture checking definitions that are experimental but may be used where capture checking
/// is enabled (dotty's `ccExperimental`), by their full names; an object stands also for its class.
const CC_EXPERIMENTAL: [&str; 25] = [
    "scala.caps",
    "scala.caps.Pure",
    "scala.caps.ExclusiveCapability",
    "scala.caps.Mutable",
    "scala.caps.Read",
    "scala.caps.Unscoped",
    "scala.caps.Stateful",
    "scala.caps.Shared",
    "scala.annotation.internal.requiresCapability",
    "scala.caps.any",
    "scala.caps.fresh",
    "scala.caps.CapSet",
    "scala.caps.Contains",
    "scala.caps.internal.consume",
    "scala.caps.use",
    "scala.caps.reserve",
    "scala.caps.assumeSafe",
    "scala.caps.rejectSafe",
    "scala.caps.unsafe",
    "scala.caps.freeze",
    "scala.caps.internal.Var",
    "scala.caps.internal",
    "scala.annotation.retains",
    "scala.annotation.retainsCap",
    "scala.annotation.retainsByName",
];

/// The definitions of `CC_EXPERIMENTAL`, looked up on first use.
#[derive(Default)]
pub struct CcExperimental {
    resolved: Option<FxHashSet<SymbolId>>,
}

impl CcExperimental {
    /// Determines whether `s` or its owner is one of the definitions (dotty's `ccException` with
    /// capture checking enabled).
    pub fn contains(&mut self, u: &mut Universe, s: SymbolId) -> bool {
        let resolved = self.resolved.get_or_insert_with(|| {
            let found = CC_EXPERIMENTAL.iter().flat_map(|full| definitions(u, full));
            found.collect()
        });
        resolved.contains(&s) || u.symbol(s).owner.is_some_and(|o| resolved.contains(&o))
    }
}

/// The package, or else the members and their object classes, named `full`.
fn definitions(u: &mut Universe, full: &str) -> Vec<SymbolId> {
    if let Some(p) = u.package(full) {
        return vec![p];
    }
    let Some((owner, name)) = full.rsplit_once('.') else { return Vec::new() };
    let owners: Vec<SymbolId> = definitions(u, owner).into_iter().filter(|&o| !u.is_module(o)).collect();
    let mut found = Vec::new();
    for owner in owners {
        for s in u.decls_named(owner, name) {
            found.push(s);
            found.extend(u.is_module(s).then(|| u.module_class(s)).flatten());
        }
    }
    found
}
