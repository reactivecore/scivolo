// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Refinements on the right of a comparison (dotty's `compareRefined` and `hasMatchingMember`).

use super::Cmp;
use super::refs::Meaning;
use crate::types::{NameId, Type, TypeId};

/// How many unions and bounds `contains_and` looks through.
const MAX_AND_DEPTH: usize = 16;

impl Cmp<'_> {
    /// `a <:` refinement `b` of `parent`: where `a` may hold an intersection and `b` has several
    /// refinements, `b` split into an intersection of its refinements, each of the class it
    /// refines; else `parent` and the refined member, else `fourthTry` (dotty's
    /// `compareRefined`, which tries `fourthTry` first for one refinement).
    pub fn compare_refined(&mut self, a: TypeId, b: TypeId, parent: TypeId) -> bool {
        if matches!(self.u.ty(parent), Type::Refined(..) | Type::And(..))
            && self.contains_and(a, MAX_AND_DEPTH)
        {
            let decomposed = self.decompose_refinements(b, &mut Vec::new());
            return self.recur(a, decomposed);
        }
        self.recur(a, parent) && self.has_matching_member(a, b) || self.fourth_try(a, b)
    }

    /// `t` as the intersection of its refinements, each applied alone to the class or
    /// intersection operand it refines (dotty's `decomposeRefinements`).
    fn decompose_refinements(&mut self, t: TypeId, refines: &mut Vec<(NameId, TypeId)>) -> TypeId {
        match *self.u.ty(t) {
            Type::Refined(parent, name, info) => {
                refines.insert(0, (name, info));
                self.decompose_refinements(parent, refines)
            }
            Type::And(x, y) => {
                let x = self.decompose_refinements(x, &mut refines.clone());
                let y = self.decompose_refinements(y, refines);
                self.u.intern_type(Type::And(x, y))
            }
            _ => {
                let parts: Vec<TypeId> =
                    refines.iter().map(|&(n, i)| self.u.intern_type(Type::Refined(t, n, i))).collect();
                parts.into_iter().reduce(|x, y| self.u.intern_type(Type::And(x, y))).unwrap_or(t)
            }
        }
    }

    /// Tells whether comparing `t` on the left can lead to an `either`: it is an intersection or
    /// holds one in a union or an upper bound, looked through `depth` deep (dotty's `containsAnd`).
    fn contains_and(&mut self, t: TypeId, depth: usize) -> bool {
        if depth == 0 {
            return false;
        }
        match *self.u.ty(t) {
            Type::And(..) => true,
            Type::Or(x, y, _) => self.contains_and(x, depth - 1) || self.contains_and(y, depth - 1),
            Type::Var(v) => {
                let (_, hi) = self.vars.bounds(v);
                self.contains_and(hi, depth - 1)
            }
            Type::TypeRef(..) | Type::Sym(..) => match self.named(t).map(|n| n.meaning) {
                Some(Meaning::Abstract(_, hi) | Meaning::Alias(hi)) => self.contains_and(hi, depth - 1),
                _ => false,
            },
            _ => false,
        }
    }

    /// Determines whether `a` has a member that conforms to the last refinement of `refined`: a
    /// refinement of `a` itself, else a member of its class under its own target name. A `def` or
    /// `var` does not conform to `{ val x: T }`, a `val`, `var` or `def x()` does to `{ def x: T }`.
    /// A method only the refinement declares must have its erased parameter types, except in
    /// bounds and self types (dotty's `hasMatchingMember`).
    pub fn has_matching_member(&mut self, a: TypeId, refined: TypeId) -> bool {
        let t = self.u.widen(a);
        self.has_matching_member_in(a, t, refined)
    }

    /// `has_matching_member` of `a` found in `t`, `a`'s widened type or a part of its
    /// intersection.
    fn has_matching_member_in(&mut self, a: TypeId, mut t: TypeId, refined: TypeId) -> bool {
        let Type::Refined(_, name, info) = *self.u.ty(refined) else { return false };
        let (mut recs, mut seen) = (Vec::new(), None);
        loop {
            match *self.u.ty(t) {
                Type::Refined(parent, n, have) if n == name => {
                    let have = self.u.rec_this_replaced(have, &recs, a);
                    let have = match seen {
                        Some(outer) => match self.bounds_and(outer, have) {
                            Some(both) => both,
                            None => return false,
                        },
                        None => have,
                    };
                    if self.sub_info(a, have, info) && self.signatures_ok(None, have, refined) {
                        return true;
                    }
                    if self.u.bounds(have).is_none() {
                        return false;
                    }
                    (seen, t) = (Some(have), parent);
                }
                Type::Rec(b, parent) => {
                    recs.push(b);
                    t = parent;
                }
                Type::Refined(parent, ..) | Type::Annotated(parent, _) => t = parent,
                Type::And(l, r) if seen.is_none() => {
                    return self.has_matching_member_in(a, l, refined)
                        || self.has_matching_member_in(a, r, refined);
                }
                _ => match self.u.dealias(t) {
                    d if d != t && matches!(self.u.ty(d), Type::Rec(..) | Type::Refined(..)) => t = d,
                    _ => break,
                },
            }
        }
        if seen.is_some() {
            return false;
        }
        let Some(class) = self.u.class_symbol(t) else { return false };
        let members = self.u.member(class, name);
        let site = match self.is_stable(a) {
            true => a,
            false => {
                let w = self.u.widen(a);
                if matches!(self.u.ty(w), Type::And(..) | Type::Refined(..)) { w } else { t }
            }
        };
        members.into_iter().any(|m| {
            let target = self.u.symbol(m).target.as_ref();
            if target.is_some_and(|target| *target != self.u.symbol(m).name) {
                return false;
            }
            let have = self.u.member_info(site, m);
            let expr = self.member_as_expr(m, have, info);
            self.sub_info(a, expr, info) && self.signatures_ok(Some(m), have, refined)
                || self.abstract_member_matches(a, m, have, info)
                || self.stable_member_matches(a, m, info)
        })
    }

    /// `info_conforms` for a member of `a` as one comparison, the GADT constraint frozen if `a`
    /// is a singleton (dotty's `isSubInfo` in `hasMatchingMember`).
    fn sub_info(&mut self, a: TypeId, have: TypeId, want: TypeId) -> bool {
        match self.u.is_singleton(a) {
            true => self.in_frozen_gadt(|c| c.restored_unless(|c| c.info_conforms(have, want))),
            false => self.restored_unless(|c| c.info_conforms(have, want)),
        }
    }

    /// The intersection of type bounds `x` and `y` (dotty's `TypeBounds.&`).
    fn bounds_and(&mut self, x: TypeId, y: TypeId) -> Option<TypeId> {
        let ((lo1, hi1), (lo2, hi2)) = (self.u.bounds(x)?, self.u.bounds(y)?);
        let (lo, hi) = (self.u.lub(lo1, lo2), self.u.glb(hi1, hi2));
        Some(self.u.intern_type(Type::Bounds(lo, hi)))
    }

    /// Whether `a.m`, for path `a` and stable value `m`, conforms to value type `want`.
    fn stable_member_matches(&mut self, a: TypeId, m: crate::SymbolId, want: TypeId) -> bool {
        let sym = self.u.symbol(m);
        let stable =
            matches!(sym.kind, crate::Kind::Val | crate::Kind::Param) && !sym.flags.has(crate::tags::MUTABLE);
        if !stable || !self.is_stable(a) || !self.is_value_type(want) {
            return false;
        }
        let selected = self.u.intern_type(Type::Sym(Some(a), m));
        self.recur_fresh(selected, want)
    }

    /// Whether abstract type member `m` of path `a`, selected on `a`, lies within the bounds
    /// `want` (dotty's `matchAbstractTypeMember`).
    fn abstract_member_matches(&mut self, a: TypeId, m: crate::SymbolId, have: TypeId, want: TypeId) -> bool {
        let abstract_member = self.u.bounds(have).is_some_and(|(lo, hi)| lo != hi);
        let (lo2, hi2) = match *self.u.ty(want) {
            Type::Bounds(lo, hi) => (lo, hi),
            Type::Alias(x) => (x, x),
            _ => return false,
        };
        if !abstract_member || !self.is_stable(a) {
            return false;
        }
        let a = self.u.by_name(a).unwrap_or(a);
        let selected = self.u.intern_type(Type::Sym(Some(a), m));
        self.recur_fresh(lo2, selected) && self.recur_fresh(selected, hi2)
    }

    /// Whether member info `have` conforms to refinement info `want`: type bounds within
    /// bounds, a method type below a method type, `=> T`, `(): T` or a value's type below `=> U`, a
    /// value's type below a value type.
    fn info_conforms(&mut self, have: TypeId, want: TypeId) -> bool {
        let bounds = |s: &mut Self, t: TypeId| match *s.u.ty(t) {
            Type::Bounds(lo, hi) => (lo, hi),
            Type::Alias(x) => (x, x),
            _ => (t, t),
        };
        match (*self.u.ty(have), *self.u.ty(want)) {
            (_, Type::Bounds(..) | Type::Alias(_)) => {
                let ((lo1, hi1), (lo2, hi2)) = (bounds(self, have), bounds(self, want));
                self.recur_fresh(lo2, lo1) && self.recur_fresh(hi1, hi2)
            }
            (Type::Method { .. }, Type::Method { .. }) => self.method_info_conforms(have, want),
            (_, Type::Method { .. } | Type::Poly { .. }) => self.recur_fresh(have, want),
            (Type::Method { params, result, .. }, Type::ByName(want))
                if self.u.params_of(params).is_empty() =>
            {
                self.recur_fresh(result, want)
            }
            (Type::Method { .. } | Type::Poly { .. }, _) => false,
            (Type::ByName(have), Type::ByName(want)) => self.recur_fresh(have, want),
            (Type::ByName(_), _) => false,
            (_, Type::ByName(want)) => self.recur_fresh(have, want),
            _ => self.recur_fresh(have, want),
        }
    }
}
