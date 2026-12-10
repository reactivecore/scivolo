// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The infos of type members met with the refinements of their prefixes' types (dotty's
//! `goRefined`, and `Denotation.meet` of an intersection only one side of which refines them).

use super::{Type, TypeId};
use crate::{Kind, SymbolId, Universe};

impl Universe {
    /// The info a refinement of `prefix`'s widened type gives type member `s`; of an intersection
    /// only one side of which refines `s` by an alias, the member's info, which meets both
    /// (`refinement_met`).
    pub fn refinement_info(&mut self, prefix: TypeId, s: SymbolId) -> Option<TypeId> {
        let met = self.met_refinement(prefix, s);
        met.or_else(|| self.own_refinement_info(prefix, s))
    }

    /// The info of type member `s` of `prefix` whose widened type is an intersection only one side
    /// of which refines `s` by an alias: the alias met with the other side's info.
    pub fn met_refinement(&mut self, prefix: TypeId, s: SymbolId) -> Option<TypeId> {
        let refined = self.own_refinement_info(prefix, s)?;
        let one_sided = matches!(self.ty(refined), Type::Alias(_)) && self.refined_on_one_side(prefix, s);
        one_sided.then(|| self.member_info(prefix, s))
    }

    /// Meets `own`, the info of type member `s` seen from `prefix`, with a refinement of the
    /// prefix's widened type (dotty's `goRefined`): the refinement's alias, else `own` if it is an
    /// alias, else the bounds of both met. Of an intersection only one side of which refines `s`,
    /// as `vi: IntV & c.type` with `type A = Int` in `IntV` and `c: Container { type A = R }`,
    /// both met as dotty's `Denotation.meet` does: `Int | R .. Int & R`.
    pub fn refinement_met(&mut self, prefix: TypeId, s: SymbolId, own: TypeId) -> TypeId {
        let Some(refined) = self.own_refinement_info(prefix, s) else { return own };
        let own_kept = matches!(self.ty(own), Type::Alias(_) | Type::Bounds(..));
        match (*self.ty(refined), *self.ty(own)) {
            (Type::Alias(_), _) if own_kept && self.refined_on_one_side(prefix, s) => {
                self.type_bounds_and(own, refined)
            }
            (Type::Alias(_), _) => refined,
            (Type::Bounds(..), Type::Bounds(..)) => self.type_bounds_and(own, refined),
            _ => own,
        }
    }

    /// The info a refinement of `prefix`'s widened type gives type member `s`, not met.
    fn own_refinement_info(&mut self, prefix: TypeId, s: SymbolId) -> Option<TypeId> {
        if self.symbol(s).kind != Kind::Type {
            return None;
        }
        let name = self.interned_name(s);
        self.refinement_named(prefix, name)
    }

    /// Whether `prefix`'s widened type is an intersection only one side of which refines type
    /// member `s`.
    fn refined_on_one_side(&mut self, prefix: TypeId, s: SymbolId) -> bool {
        let widened = self.widen(prefix);
        let widened = self.dealias(widened);
        let Type::And(a, b) = *self.ty(widened) else { return false };
        self.own_refinement_info(a, s).is_some() != self.own_refinement_info(b, s).is_some()
    }
}
