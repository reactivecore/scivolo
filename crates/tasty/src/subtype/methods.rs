// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Method types against method types (dotty's `compareMethod`, `matchingMethodParams` and the
//! `isSubInfo` of `hasMatchingMember`).

use super::Cmp;
use crate::types::{Type, TypeId};
use crate::{Binder, NameId};

/// Two method types with the parameters of the right one renamed to those of the left one.
struct Aligned {
    binder: Binder,
    names: Vec<NameId>,
    /// The parameter types of the left one, repeated ones whole.
    params: Vec<TypeId>,
    left: Vec<TypeId>,
    right: Vec<TypeId>,
    results: [TypeId; 2],
}

impl Cmp<'_> {
    /// Determines whether polymorphic method type `a` is below `b`, as the `apply` of a `[A] => A => A`
    /// against another: the erased parameters the same, the bounds of `b`'s type parameters within
    /// `a`'s with the constraint frozen, so the open `X` of `[A <: X] => List[A] => A` takes no
    /// `[A <: Int] => List[A] => A`, the results below each other (dotty's `comparePoly` with
    /// `matchingPolyParams`).
    pub fn compare_polys(&mut self, a: TypeId, b: TypeId) -> bool {
        let Type::Poly { binder: b1, params: p1, result: r1 } = *self.u.ty(a) else { return false };
        let Type::Poly { binder: b2, params: p2, result: r2 } = *self.u.ty(b) else { return false };
        let (p1, p2) = (self.u.params_of(p1).to_vec(), self.u.params_of(p2).to_vec());
        self.consistent_params((a, false), b)
            && self.compare_binders((b1, &p1, r1), (b2, &p2, r2), Self::recur_fresh_frozen)
    }

    /// Determines whether method type `a` is below method type `b`: parameter types the same, `b`
    /// implicit only if `a` is, results below each other (dotty's `compareMethod`).
    pub fn compare_methods(&mut self, a: TypeId, b: TypeId) -> bool {
        let Some(m) = self.aligned(a, b) else { return false };
        if !m.left.iter().zip(&m.right).all(|(&x, &y)| self.recur_frozen(x, y) && self.recur_frozen(y, x)) {
            return false;
        }
        self.compared_methods.push(m.binder);
        let [r1, r2] = self.params_as_skolems(&m);
        let below = self.recur_fresh(r1, r2);
        self.compared_methods.pop();
        below
    }

    /// Determines whether member info `a` implements refinement info `b`, both method types: each
    /// parameter type of `b` below that of `a` with the constraint frozen, the result infos below
    /// each other, curried methods clause by clause (dotty's relaxed `isSubInfo` of
    /// `hasMatchingMember`, contravariant in the parameter types).
    pub fn method_info_conforms(&mut self, a: TypeId, b: TypeId) -> bool {
        let Some(m) = self.aligned(a, b) else { return false };
        if !m.left.iter().zip(&m.right).all(|(&x, &y)| self.recur_frozen(y, x)) {
            return false;
        }
        let [r1, r2] = self.params_as_skolems(&m);
        match (self.u.ty(r1), self.u.ty(r2)) {
            (Type::Method { .. }, Type::Method { .. }) => self.method_info_conforms(r1, r2),
            _ => self.recur_fresh(r1, r2),
        }
    }

    /// `a` and `b` aligned, if both are method types with as many parameters, the same ones
    /// erased, and `b` is implicit only if `a` is.
    fn aligned(&mut self, a: TypeId, b: TypeId) -> Option<Aligned> {
        let erased = |s: &mut Self, t: TypeId| {
            let params = s.u.method(t).map(|m| m.param_types()).unwrap_or_default();
            params.into_iter().map(|p| s.u.is_erased_param(p)).collect::<Vec<_>>()
        };
        if erased(self, a) != erased(self, b) {
            return None;
        }
        let Type::Method { binder: b1, params: p1, result: r1, implicit: i1, .. } = *self.u.ty(a) else {
            return None;
        };
        let Type::Method { binder: b2, params: p2, result: r2, implicit: i2, .. } = *self.u.ty(b) else {
            return None;
        };
        let (p1, p2) = (self.u.params_of(p1).to_vec(), self.u.params_of(p2).to_vec());
        if p1.len() != p2.len() || !i1 && i2 {
            return None;
        }
        let names: Vec<_> = p2.iter().map(|&(n, _)| n).collect();
        let refs: Vec<TypeId> =
            (0..p1.len() as u32).map(|i| self.u.intern_type(Type::Param(b1, i))).collect();
        let own = |s: &mut Self, t: TypeId| s.u.param_syms_as_refs(t, &p1, b1);
        let theirs = |s: &mut Self, t: TypeId| {
            let t = s.u.param_syms_as_refs(t, &p2, b2);
            s.u.subst(t, b2, &names, &refs)
        };
        let pairs: Vec<_> =
            p1.iter().zip(&p2).map(|(&(_, x), &(_, y))| self.u.repeated_elems_of_both(x, y)).collect();
        let left = pairs.iter().map(|&(x, _)| own(self, x)).collect();
        let right = pairs.iter().map(|&(_, y)| theirs(self, y)).collect();
        let results = [own(self, r1), theirs(self, r2)];
        let params = p1.iter().map(|&(_, x)| own(self, x)).collect();
        Some(Aligned { binder: b1, names, params, left, right, results })
    }

    /// The results of aligned methods `m` with the references to their parameters replaced by
    /// skolems of the left parameter types (dotty's `TermParamRef`s of the left method type).
    fn params_as_skolems(&mut self, m: &Aligned) -> [TypeId; 2] {
        let binder = m.binder;
        let mentions = |u: &mut crate::Universe, r: TypeId| {
            u.any_part(r, &mut |u, x| u.param_ref(x).is_some_and(|(b, _)| b == binder))
        };
        if !m.results.iter().any(|&r| mentions(self.u, r)) {
            return m.results;
        }
        let skolems: Vec<TypeId> = m.params.iter().map(|&p| self.u.fresh_skolem(p)).collect();
        m.results.map(|r| self.u.subst(r, binder, &m.names, &skolems))
    }
}
