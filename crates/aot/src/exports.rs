// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/linker/Reach.scala
//   tools/src/main/scala/scala/scalanative/codegen/llvm/AbstractCodeGen.scala
//! The functions `@exported` and `@exportAccessors` define, which C calls by their C names.

use crate::R;
use crate::classes::ClassId;
use crate::reach::Reach;
use nir::{Attr, Defn, DefnKind, Pool};

/// The owners of the runtime's exported functions, which the codegen reaches where its C runtime
/// calls them.
const RUNTIME_OWNERS: [&str; 2] = ["scala.scalanative.runtime.", "java.lang.Thread$"];

/// Determines the C name function `defn` is defined under, as Scala Native's
/// `AbstractCodeGen.mangled`: that of an extern member, but not of an extern redirect (an
/// `@alwaysinline` one without `Attr::Extern`, which `unsafe.externRedirect` defines).
pub fn c_name(pool: &Pool, defn: &Defn) -> Option<String> {
    if !matches!(defn.kind, DefnKind::Define { .. }) {
        return None;
    }
    let name = nir::demangle::extern_name(pool.member_sig(defn.name)?)?;
    let inline = defn.attrs.iter().any(|a| matches!(a, Attr::AlwaysInline));
    let redirect = inline && !defn.attrs.iter().any(Attr::is_extern);
    (!redirect).then_some(name)
}

impl Reach<'_> {
    /// Reaches the exported functions of the classes, modules and traits linked from `first` on,
    /// as Scala Native's `Reach.reachExported` does for each one it reaches: the functions
    /// `@exported` and `@exportAccessors` define in an object. Not those of `RUNTIME_OWNERS`.
    pub fn reach_exported(&mut self, first: ClassId) -> R<()> {
        for cls in first..self.classes.all.len() as ClassId {
            let top = self.classes.get(cls).name;
            if RUNTIME_OWNERS.iter().any(|owner| self.world.pool.top_name(top).starts_with(owner)) {
                continue;
            }
            let members = self.world.members(top).map_err(|e| e.to_string())?.to_vec();
            for g in members {
                if !self.world.pool.member_sig(g).is_some_and(|sig| sig.starts_with('C')) {
                    continue;
                }
                let defn = self.world.defn(g).map_err(|e| e.to_string())?;
                if c_name(&self.world.pool, &defn).is_some() {
                    self.func(g)?;
                }
            }
        }
        Ok(())
    }
}
