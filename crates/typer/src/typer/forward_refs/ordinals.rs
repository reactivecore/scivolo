// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/SyntheticMembers.scala
//! The references of the `ordinal` of a sum mirror, an anonymous class or a local companion
//! object, to the children of its sealed class (dotty's `ordinalBody`, `case _: K2 => 1`).

use crate::defn::MIRRORED_MONO_TYPE;
use crate::tpd::{AnonMirror, Tpd};
use crate::typer::Typer;
use rustc_hash::FxHashMap;
use tasty::{SymbolId, Universe};

/// The children the `ordinal` of each local companion object of a unit names, by the object's
/// class.
pub struct OrdinalRefs {
    companions: FxHashMap<SymbolId, Vec<SymbolId>>,
}

impl OrdinalRefs {
    /// Finds the local objects of `t`'s unit that are the sum mirrors of their companion classes.
    pub fn of_unit(t: &mut Typer<'_>) -> Self {
        let is_local =
            |u: &Universe, s: SymbolId| u.symbol(s).owner.is_some_and(|o| u.symbol(o).kind.is_term());
        let classes: Vec<SymbolId> = t
            .syms
            .def_trees
            .keys()
            .copied()
            .filter(|&s| t.u.is_module_class(s) && is_local(t.u, s))
            .collect();
        let children = classes.into_iter().map(|c| (c, t.companion_ordinal_children(c)));
        OrdinalRefs { companions: children.filter(|(_, children)| !children.is_empty()).collect() }
    }

    /// Lists the children the `ordinal` of local companion object class `class` refers to, at its
    /// definition; none for another class.
    pub fn of_companion(&self, u: &Universe, class: SymbolId) -> Vec<SymbolId> {
        named_by_cases(u, self.companions.get(&class).cloned().unwrap_or_default())
    }

    /// Lists the children the `ordinal` of anonymous sum mirror class `class` refers to, at its
    /// creation: of the sealed class its `MirroredMonoType` names; none for another class.
    pub fn of_anonymous(&self, tpd: &Tpd, u: &mut Universe, class: SymbolId) -> Vec<SymbolId> {
        if tpd.anon_mirror(class) != Some(AnonMirror::Sum) {
            return Vec::new();
        }
        let mono = u.decls_named(class, MIRRORED_MONO_TYPE).first().copied();
        let sealed = mono.and_then(|m| u.alias_of(m)).and_then(|t| u.class_symbol(t));
        let children = sealed.and_then(|s| u.queried_children(s)).unwrap_or_default();
        named_by_cases(u, children)
    }
}

/// The `children` the cases of an `ordinal` name: objects and classes without type parameters; a
/// class with them is matched as `K2[?]`, which names no symbol.
fn named_by_cases(u: &Universe, children: Vec<SymbolId>) -> Vec<SymbolId> {
    children.into_iter().filter(|&c| u.type_params(c).is_empty()).collect()
}
