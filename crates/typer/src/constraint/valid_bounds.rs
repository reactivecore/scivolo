// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/OrderingConstraint.scala
//! Instantiating a type variable with the bounds of the others kept free of themselves (dotty's
//! `replace` and `validBoundFor`).

use super::Constraint;
use super::unify::meet;
use crate::typer::zonk::zonked;
use tasty::{ANY, NOTHING, Type, TypeId, TypeVars, Universe, VarId};

impl Constraint {
    /// Instantiates `v` to `t` and drops each variable that thereby is a part of its own bounds
    /// from them (dotty's `replace`, which keeps each bound valid by `validBoundsFor`):
    /// - a variable `t` without instance, also as `v`, as `?0 <: ?1` for `?1 := ?0`;
    /// - a type member selected on `v` that `t` makes an alias of the variable, as
    ///   `?0 >: true | ?1.St` for `?1` instantiated to a value of type `W[?0]` with
    ///   `type W[T] = S { type St = T }`.
    pub fn replace(&mut self, u: &mut Universe, v: VarId, t: TypeId) {
        self.instantiate(v, t);
        if let Some(w) = u.var(t).filter(|&w| w != v && self.instance(w).is_none()) {
            self.drop_from_own_bounds(u, w);
            return;
        }

        for w in self.open_vars_in(u, t) {
            self.drop_from_own_bounds(u, w);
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
    fn open_vars_in(&self, u: &mut Universe, t: TypeId) -> Vec<VarId> {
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
    /// its unions and intersections, as `?5 | Int` for `?5` (dotty's `validBoundFor`).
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
                let alias = dealiased(u, zonked);
                if alias == zonked {
                    return t;
                }
                let without = self.without_self(u, alias, v, lower);
                return if without != alias { without } else { t };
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

/// `t` dealiased; a member selected on a union of values as what it stands for on each of them if
/// that is the same (dotty's `goOr` of `findMember`).
fn dealiased(u: &mut Universe, t: TypeId) -> TypeId {
    if let Type::Sym(Some(pre), s) = *u.ty(t)
        && let Type::Or(p, q, _) = *u.ty(pre)
    {
        let [on_p, on_q] = [p, q].map(|x| {
            let selected = u.intern_type(Type::Sym(Some(x), s));
            dealiased(u, selected)
        });
        return if on_p == on_q { on_p } else { t };
    }
    u.dealias(t)
}
