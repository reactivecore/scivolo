// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! The first two tries of a comparison (dotty's `firstTry`, by the right-hand side, and
//! `secondTry`, by the left), and named types on the right (`compareNamed`, `thirdTryNamed`).

use super::Cmp;
use super::refs::{Meaning, Named};
use crate::tags::PRIVATE;
use crate::types::{Type, TypeId, VarId};
use crate::{Kind, SymbolId};

impl Cmp<'_> {
    pub fn first_try(&mut self, a: TypeId, b: TypeId) -> bool {
        if matches!(self.u.ty(a), Type::Error) {
            return true;
        }
        match *self.u.ty(b) {
            Type::Error => true,
            Type::Var(v) => match self.settled_instance(v) {
                Some(t) => self.recur(a, t),
                None => self.second_try(a, b),
            },
            Type::Wildcard(bounds) => match bounds.map(|t| *self.u.ty(t)) {
                Some(Type::Bounds(_, hi)) => self.below_wildcard(a, hi),
                _ => true,
            },
            Type::Annotated(p, _) => self.recur(a, p),
            Type::This(c2) => match *self.u.ty(a) {
                Type::This(c1) => {
                    self.path_symbol(c1).is_some() && self.path_symbol(c1) == self.path_symbol(c2)
                }
                _ => self.second_try(a, b),
            },
            Type::And(x, y) => self.recur(a, x) && self.recur(a, y),
            Type::Or(x, y, _) if x == y => self.recur(a, x),
            Type::Sym(_, s) if s == self.u.defn().from_java_object => self.recur(a, crate::ANY),
            Type::TypeRef(..) | Type::TermRef(..) | Type::Sym(..) => self.compare_named(a, b),
            _ => self.second_try(a, b),
        }
    }

    /// Tells whether `a` conforms to a wildcard of upper bound `hi`; `Any`, the bound of a type
    /// variable of any kind, admits type constructors as well.
    fn below_wildcard(&mut self, a: TypeId, hi: TypeId) -> bool {
        hi == crate::ANY || self.recur(a, hi)
    }

    /// Tells whether `a` conforms to the named type `b`. If only refinements declare `b` as an
    /// alias, as `x.Q` of a stable `x: S { type Q = Int }`, what it stands for decides (dotty's
    /// `compareNamed` with `canDropAlias`).
    fn compare_named(&mut self, a: TypeId, b: TypeId) -> bool {
        let Some(n2) = self.compared(b) else { return self.second_try(a, b) };
        if let Meaning::Alias(alias) = n2.meaning {
            if self.recur(a, alias) {
                return true;
            }
            if n2.sym.is_none() && n2.prefix.is_some_and(|p| self.is_stable(p)) {
                return false;
            }
        }
        let Some(n1) = self.compared(a) else { return self.second_try(a, b) };
        if let Meaning::Alias(alias) = n1.meaning
            && self.recur(alias, b)
        {
            return true;
        }
        match (n1.sym, n2.sym) {
            (Some(s1), Some(s2)) if s1 == s2 => {
                self.owned_by_package(s1)
                    || self.sub_prefix_of(s1, n1.prefix, n2.prefix)
                    || self.third_try_named(a, b, n2)
            }
            (Some(s1), Some(s2))
                if self.same_name_member(s1, s2) && self.sub_prefix_both(n1.prefix, n2.prefix) =>
            {
                true
            }
            (None, None) if n1.same_unresolved(&n2) || self.same_refined_member(a, b) => true,
            _ => self.third_try_named(a, b, n2),
        }
    }

    /// Whether distinct members `s1` and `s2` share a name and a signature that is not a method's,
    /// are not private and are not both classes, so that references through related prefixes
    /// are the same member.
    pub fn same_name_member(&mut self, s1: SymbolId, s2: SymbolId) -> bool {
        let (m1, m2) = (self.u.symbol(s1), self.u.symbol(s2));
        let kind = |k: Kind| matches!(k, Kind::Type | Kind::Class | Kind::Val);
        let member = |o: Option<SymbolId>| o.is_some_and(|o| self.u.symbol(o).kind == Kind::Class);
        m1.name == m2.name
            && kind(m1.kind)
            && kind(m2.kind)
            && m1.kind.is_term() == m2.kind.is_term()
            && !(m1.kind == Kind::Class && m2.kind == Kind::Class)
            && !m1.flags.has(PRIVATE)
            && !m2.flags.has(PRIVATE)
            && member(m1.owner)
            && member(m2.owner)
    }

    /// Whether `s` is owned by a package.
    fn owned_by_package(&mut self, s: SymbolId) -> bool {
        self.u.symbol(s).owner.is_some_and(|o| self.u.symbol(o).kind == Kind::Package)
    }

    pub fn second_try(&mut self, a: TypeId, b: TypeId) -> bool {
        match *self.u.ty(a) {
            Type::TypeRef(..) | Type::TermRef(..) | Type::Sym(..) => {
                let named = self.compared(a);
                match named.map(|n| (n.meaning, n.prefix)) {
                    Some((Meaning::Alias(alias), _)) if self.recur(alias, b) => return true,
                    Some((Meaning::Alias(alias), Some(prefix)))
                        if self.is_stable(prefix) && !matches!(self.u.ty(alias), Type::Match { .. }) =>
                    {
                        return self.lifted_left(a, b);
                    }
                    Some((Meaning::Class(c), _)) if c == self.u.defn().nothing && self.is_value_type(b) => {
                        return true;
                    }
                    _ => {}
                }
                self.third_try(a, b)
            }
            Type::Var(v) => match self.settled_instance(v) {
                Some(t) => self.recur(t, b),
                None => self.assumes_params || self.var_below(a, v, b),
            },
            Type::Wildcard(bounds) => match bounds.map(|t| *self.u.ty(t)) {
                Some(Type::Bounds(lo, _)) => self.recur(lo, b),
                _ => true,
            },
            Type::And(x, y) if x == y => self.recur(x, b),
            Type::Or(x, y, soft) => match self.compare_atoms(a, b, false) {
                Some(decided) => decided,
                None => self.union_below(x, y, soft, b),
            },
            Type::Annotated(p, _) => self.recur(p, b),
            Type::Param(..) => self.is_assumed_param(a) || self.third_try(a, b),
            Type::Match { .. } => match self.reduced(a) {
                Some(r) => self.recur(r, b),
                None => self.third_try(a, b),
            },
            _ => self.third_try(a, b),
        }
    }

    /// `v <: b` for variable `a = v` without instance: through its upper bound, else by
    /// constraining it unless `b` was reached through a lower bound on the right (dotty's
    /// `compareTypeParamRef` on the left).
    fn var_below(&mut self, a: TypeId, v: VarId, b: TypeId) -> bool {
        if let Some(w) = self.open_var(b)
            && self.vars.is_ordered_below(self.u, v, w)
        {
            return true;
        }
        let hi = self.upper_type(v);
        if self.recur_frozen(hi, b) {
            return true;
        }
        match self.can_constrain(v) && !self.approx.high {
            false => self.third_try(a, b),
            true => self.vars.add_upper(self.u, v, b),
        }
    }

    /// Gives the upper bound of variable `v` without the variables ordered above it (dotty's
    /// `bounds(v).hi`).
    pub fn upper_type(&mut self, v: VarId) -> TypeId {
        let types = self.vars.type_bound_above(self.u, v);
        types.into_iter().reduce(|x, y| self.u.intern_type(Type::And(x, y))).unwrap_or(crate::ANY)
    }

    /// Finds the variable without instance that `t` is, also as the instance of others.
    fn open_var(&self, t: TypeId) -> Option<VarId> {
        let mut v = self.u.var(t)?;
        while let Some(instance) = self.vars.instance(v) {
            v = self.u.var(instance)?;
        }
        Some(v)
    }

    /// `a <: b` for a named type `b` that is not an alias of a supertype of `a`.
    pub fn third_try_named(&mut self, a: TypeId, b: TypeId, n2: Named) -> bool {
        match n2.meaning {
            Meaning::Abstract(lo, hi) => {
                !self.is_bottom(lo)
                    && self.recur_approx(a, lo, false)
                    && (!self.untrusted || self.recur_approx(a, hi, false))
                    || self.gadt_above(a, b)
                    || self.above_by_hidden_gadt(a, b)
                    || self.lifted_right(a, b)
                    || self.fourth_try(a, b)
            }
            Meaning::Class(c) if self.u.type_params(c).is_empty() => {
                let builtins = self.u.defn();
                if c == builtins.any_kind || self.is_bottom(a) {
                    return true;
                }
                if self.u.lambda(a).is_some() {
                    return false;
                }
                if c == builtins.any || c == builtins.singleton && self.is_stable_operand(a) {
                    return true;
                }
                self.try_base_type(a, b, c)
            }
            Meaning::Class(c) if self.u.is_java_defined(c) => {
                let base = self.non_expr_base_type(a, c);
                base.is_some_and(|base| self.u.class_symbol(base) == Some(c)) || self.fourth_try(a, b)
            }
            Meaning::Class(_) => {
                let constructor = self.constructor_arity(a).is_some();
                match constructor.then(|| self.eta_expand(b)).flatten() {
                    Some(eta) => self.recur(a, eta),
                    None => self.fourth_try(a, b),
                }
            }
            _ => self.fourth_try(a, b),
        }
    }

    /// `a <: b` through the instance of class `c`, `b`'s class, that `a` derives.
    pub fn try_base_type(&mut self, a: TypeId, b: TypeId, c: SymbolId) -> bool {
        let widened = self.u.widen(a);
        match self.non_expr_base_type(a, c) {
            Some(base) if base != a && self.base_type_ok(a, b) => {
                let and = matches!(self.u.ty(widened), Type::And(..));
                match and || matches!(self.u.ty(base), Type::Or(..)) {
                    true => self.either(|s| s.recur(base, b), |s| s.fourth_try(a, b)),
                    false => self.recur(base, b),
                }
            }
            _ => self.fourth_try(a, b),
        }
    }
}
