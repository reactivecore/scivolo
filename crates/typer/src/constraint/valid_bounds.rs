// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/OrderingConstraint.scala
//! Instantiating a type variable with the bounds of the others kept free of themselves (dotty's
//! `replace` and `validBoundFor`).

use super::Constraint;
use super::unify::meet;
use crate::typer::wild_approx::selected_prefix;
use crate::typer::zonk::zonked;
use tasty::{ANY, NOTHING, Type, TypeId, TypeVars, Universe, VarId};

impl Constraint {
    /// Instantiates `v` to `t` and drops each variable that thereby is a part of its own bounds
    /// from them (dotty's `replace`, which keeps each bound valid by `validBoundsFor`):
    /// - a variable `t` without instance, also as `v`, as `?0 <: ?1` for `?1 := ?0`;
    /// - a type member selected on `v` that `t` makes an alias of the variable, as
    ///   `?0 >: true | ?1.St` for `?1` instantiated to a value of type `W[?0]` with
    ///   `type W[T] = S { type St = T }`.
    ///
    /// If `t` has variables without instance, the upper bound of `v` bounds the variables below `v`
    /// in its place, which may be among them. If `t` is a variable, it takes the bounds of `v` too.
    pub fn replace(&mut self, u: &mut Universe, v: VarId, t: TypeId) {
        let (below, above) = self.bounds(v);
        if t == NOTHING {
            self.drop_selected_on(u, v);
        }
        self.instantiate(v, t);
        if !self.open_vars_in(u, t).is_empty() {
            self.drop_from_upper_bounds(u, v, above);
        }
        if let Some(w) = u.var(t).filter(|&w| w != v && self.instance(w).is_none()) {
            self.drop_from_own_bounds(u, w);
            self.join_bounds(u, w, (below, above));
            return;
        }

        for w in self.open_vars_in(u, t) {
            self.drop_from_own_bounds(u, w);
        }
    }

    /// Replaces `v` by its upper bound `above` among the parts of the upper bounds of the variables
    /// without instance (dotty's `addToConstraint` and `addBoundTransitively` have passed it on),
    /// and drops `v` where the lower bound does not conform to `above`, as `1` to `x.St` (dotty
    /// refuses the ordering then, and `canDefineFurther` instantiates the variable). `v` stays where
    /// it is a declared bound that is a type, no ordering (`declare_upper_vars`), as `R` of `R1` in
    /// `f[R].apply[R1 <: R]`, whose instance bounds `R1`.
    fn drop_from_upper_bounds(&mut self, u: &mut Universe, v: VarId, above: TypeId) {
        for w in self.pending_from(0).collect::<Vec<_>>() {
            let (lo, hi) = self.bounds(w);
            let ordered = u.operands(hi, false).into_iter().any(|p| u.var(p) == Some(v));
            if ordered && !self.is_declared_upper_var(u, w, v) {
                let rest = self.without_self(u, hi, v, false);
                let hi = match u.is_subtype_frozen_in(lo, above, self) {
                    true if rest == ANY => above,
                    true => u.glb(rest, above),
                    false => rest,
                };
                self.set(w, lo, hi);
                self.pass_upper_vars(w, v);
            }
        }
    }

    /// Adds bounds `lo` and `hi`, those of a variable instantiated to `w`, to `w` where its own do not
    /// lie within them: `Dog` for `?T := ?A`, `?T >: Dog` and `?A >: x.St`, a member that stands for
    /// `?T`. Left out are a bound that still has `w` as a part, as `?A | Null` for `?A`, and the
    /// type members of open variables in `hi`, which `w` is not known to conform to.
    fn join_bounds(&mut self, u: &mut Universe, w: VarId, (lo, hi): (TypeId, TypeId)) {
        let lo = self.without_self(u, lo, w, true);
        let lo = if self.open_vars_in(u, lo).contains(&w) { NOTHING } else { lo };
        let own = self.bounds(w);
        let mut joined = (u.lub_in(own.0, lo, self), own.1);

        for part in u.operands(hi, false) {
            let part = self.without_self(u, part, w, false);
            if part == ANY {
                continue;
            }
            if selected_prefix(u, part).is_none() && !self.open_vars_in(u, part).contains(&w) {
                joined.1 = u.glb_in(joined.1, part, self);
            }
        }
        if joined != own {
            self.set(w, joined.0, joined.1);
        }
    }

    /// Drops `w` from the parts of its bounds.
    fn drop_from_own_bounds(&mut self, u: &mut Universe, w: VarId) {
        let (lo, hi) = self.bounds(w);
        let bounds = (self.without_self(u, lo, w, true), self.without_self(u, hi, w, false));
        if bounds != (lo, hi) {
            self.set(w, bounds.0, bounds.1);
        }
    }

    /// The variables without instance in `t`, an instance of another taken into account.
    pub fn open_vars_in(&self, u: &mut Universe, t: TypeId) -> Vec<VarId> {
        if !u.has_var(t) {
            return Vec::new();
        }
        let t = zonked(u, self, t, false);
        let mut open = Vec::new();
        u.for_each_part(t, &mut |u, part| open.extend(u.var(part)));
        open.sort_unstable_by_key(|v| v.0);
        open.dedup();
        open.retain(|&w| self.instance(w).is_none());
        open
    }

    /// `t`, a lower bound of `v` if `lower` else an upper one, without `v`, also as the instance
    /// of another variable or as what a type member selected on one stands for, among the parts of
    /// its unions and intersections, as `?5 | Int` for `?5`; a value of type `v`
    /// among those of a lower bound counts as `v` (dotty's `validBoundFor`, and `sanitize` in
    /// `addOneBound`).
    pub fn without_self(&self, u: &mut Universe, t: TypeId, v: VarId, lower: bool) -> TypeId {
        let (a, b) = match *u.ty(t) {
            Type::Var(x) if x == v => return if lower { NOTHING } else { ANY },
            Type::Var(x) => {
                let Some(i) = self.instance(x) else { return t };
                let without = self.without_self(u, i, v, lower);
                return if without != i { without } else { t };
            }
            Type::Or(a, b, _) | Type::And(a, b) => (a, b),
            Type::Sym(Some(_), _) | Type::TypeRef(..) if u.has_var(t) => {
                let zonked = zonked(u, self, t, false);
                let alias = dealiased(u, zonked, lower);
                if alias == zonked {
                    return t;
                }
                let without = self.without_self(u, alias, v, lower);
                return if without != alias { without } else { t };
            }
            Type::Sym(..) | Type::TermRef(..) if lower => {
                let widened = u.widen(t);
                if widened == t || !u.has_var(widened) {
                    return t;
                }
                let without = self.without_self(u, widened, v, lower);
                return if without != widened { without } else { t };
            }
            _ => return t,
        };
        let (x, y) = (self.without_self(u, a, v, lower), self.without_self(u, b, v, lower));
        match *u.ty(t) {
            _ if (x, y) == (a, b) => t,
            Type::Or(..) if x == NOTHING => y,
            Type::Or(..) if y == NOTHING => x,
            Type::Or(..) => u.lub(x, y),
            _ => meet(u, x, y),
        }
    }

    /// `Nothing` if `t` is an application of a variable instantiated to it, as the type `F[Int]` of
    /// `f()` for `def f[F[_]](): F[Int]`, else `t` (dotty's `appliedTo` of `Nothing`).
    pub fn unapplied_nothing(&self, u: &mut Universe, t: TypeId) -> TypeId {
        let instance = u.applied(t).and_then(|(c, _)| u.var(c)).and_then(|v| self.instance(v));
        let nothing = instance.is_some_and(|i| i == NOTHING || u.class_symbol(i) == Some(u.defn().nothing));
        if nothing { NOTHING } else { t }
    }
}

/// `t`, a lower bound of a variable if `lower` else an upper one, dealiased; an abstract member
/// selected on a union of values as its upper bound if `lower`, else as its lower one, which the
/// variable is compared with, unless that says nothing.
pub fn dealiased(u: &mut Universe, t: TypeId, lower: bool) -> TypeId {
    let alias = u.dealias(t);
    match u.union_member_bounds(alias) {
        Some((_, hi)) if lower && !u.is_exactly(hi, u.defn().any) => hi,
        Some((lo, _)) if !lower && !u.is_nothing(lo) => lo,
        _ => alias,
    }
}
