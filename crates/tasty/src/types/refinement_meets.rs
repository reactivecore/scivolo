// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The infos of type members met with the refinements of their prefixes' types (dotty's
//! `goRefined`, and `Denotation.meet` of an intersection only one side of which refines them).

use super::{Type, TypeId};
use crate::{ANY, Kind, SymbolId, Universe};

/// What the refinements of a prefix's type say about the alias a type member of it is.
pub enum RefinedAlias {
    /// Nothing: no refinement gives it one.
    None,
    To(TypeId),
    /// None: the refinement of one side of an intersection met with the other side's member gives
    /// it bounds.
    Bounds,
}

impl Universe {
    /// The info a refinement of `prefix`'s widened type gives type member `s`; of an intersection
    /// only one side of which refines `s` by an alias, the member's info, which meets both
    /// (`refinement_met`).
    pub fn refinement_info(&mut self, prefix: TypeId, s: SymbolId) -> Option<TypeId> {
        let refined = self.own_refinement_info(prefix, s)?;
        Some(self.met_with_other_side(prefix, s, refined).unwrap_or(refined))
    }

    /// Determines the alias that refinements of `prefix`'s widened type give type member `s`, as
    /// `Int` for `T` of `C { type T = Int }`, from the info `refinement_info` determines.
    pub fn refined_alias(&mut self, prefix: TypeId, s: SymbolId) -> RefinedAlias {
        let Some(refined) = self.own_refinement_info(prefix, s) else { return RefinedAlias::None };
        let met = self.met_with_other_side(prefix, s, refined);
        match (self.type_alias(met.unwrap_or(refined)), met) {
            (Some(alias), _) => RefinedAlias::To(alias),
            (None, Some(_)) => RefinedAlias::Bounds,
            (None, None) => RefinedAlias::None,
        }
    }

    /// The info of type member `s` of `prefix` whose widened type is an intersection only one side
    /// of which refines `s` by an alias: the alias met with the other side's info.
    pub fn met_refinement(&mut self, prefix: TypeId, s: SymbolId) -> Option<TypeId> {
        let refined = self.own_refinement_info(prefix, s)?;
        self.met_with_other_side(prefix, s, refined)
    }

    /// Meets `refined`, the info refinements of `prefix`'s type give `s`, as `met_refinement` does.
    fn met_with_other_side(&mut self, prefix: TypeId, s: SymbolId, refined: TypeId) -> Option<TypeId> {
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

    /// Intersects type bounds or aliases `a` and `b`: the one within the other, else the bounds
    /// from the union of their lower to the intersection of their upper bounds (dotty's
    /// `TypeBounds.&`), so `= A` and `<: Int` meet as `>: A <: A & Int`; `safe_bounds_and`
    /// where `meet_unless_deep` decides.
    pub fn type_bounds_and(&mut self, a: TypeId, b: TypeId) -> TypeId {
        self.meet_unless_deep(|u| u.compared_bounds_and(a, b), |u| u.safe_bounds_and(a, b))
    }

    /// Intersects type bounds or aliases `a` and `b` without comparing: the bounds from
    /// `lo1 | lo2` to `hi1 & hi2`, the upper bound one side where both are the same or a side is
    /// `Any` (dotty's `safe_&`).
    pub fn safe_bounds_and(&mut self, a: TypeId, b: TypeId) -> TypeId {
        let ((lx, hx), (ly, hy)) = (self.bounds_or_alias(a), self.bounds_or_alias(b));
        let lo = self.intern_type(Type::Or(lx, ly, true));
        let hi = match () {
            _ if hx == hy || hy == ANY => hx,
            _ if hx == ANY => hy,
            _ => self.intern_type(Type::And(hx, hy)),
        };
        self.intern_type(Type::Bounds(lo, hi))
    }

    fn compared_bounds_and(&mut self, a: TypeId, b: TypeId) -> TypeId {
        let ((lx, hx), (ly, hy)) = (self.bounds_or_alias(a), self.bounds_or_alias(b));
        if self.is_subtype(lx, ly) && self.is_subtype(hy, hx) {
            return b;
        }
        if self.is_subtype(ly, lx) && self.is_subtype(hx, hy) {
            return a;
        }
        let (lo, hi) = (self.lub(lx, ly), self.glb(hx, hy));
        self.intern_type(Type::Bounds(lo, hi))
    }

    /// The lower and upper bound of bounds or alias `t`.
    fn bounds_or_alias(&self, t: TypeId) -> (TypeId, TypeId) {
        match *self.ty(t) {
            Type::Bounds(lo, hi) => (lo, hi),
            Type::Alias(x) => (x, x),
            _ => (t, t),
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
