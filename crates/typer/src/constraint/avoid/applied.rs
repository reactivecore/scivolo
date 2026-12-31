// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Avoidance in type lambdas and in applications of aliases, match aliases, abstract types and
//! type parameters (dotty's `derivedAppliedType` of an `ApproximatingTypeMap`).

use super::super::levels::LOCAL_REF_DEPTH;
use super::super::{At, Constraint};
use tasty::approx::{self, Approx};
use tasty::{Kind, Type, TypeId, TypeVars, Universe};

impl Constraint {
    /// Approximates type lambda `t` at variance `v` by its body avoided, as `[X] =>> Either[i.type, X]`
    /// by `[X] =>> Either[Int, X]` (dotty's `mapOverLambda`); `None` if a bound of its parameters
    /// refers to a local symbol.
    pub fn avoided_lambda(&mut self, u: &mut Universe, t: TypeId, at: At, v: i32) -> Option<TypeId> {
        let Type::Lambda { binder, params, result } = *u.ty(t) else { return None };
        let bounds = u.params_of(params).to_vec();
        if bounds.iter().any(|&(_, b)| self.refers_to_local(u, b, at, LOCAL_REF_DEPTH)) {
            return None;
        }
        let result = self.avoided(u, result, at, v)?;
        Some(u.intern_type(Type::Lambda { binder, params, result }))
    }

    /// Tells whether `tycon` names an alias, a match alias, an abstract type or a type parameter.
    pub fn is_type_member_or_param(&self, u: &mut Universe, tycon: TypeId) -> bool {
        u.referenced(tycon).is_some_and(|s| matches!(u.symbol(s).kind, Kind::Type | Kind::TypeParam))
    }

    /// Approximates `t`, the application `tycon[args]` of an alias, match alias, abstract type or
    /// type parameter that is not local, at variance `v`, its arguments avoided at their
    /// parameters' variances:
    /// - a match type that reduces by what it reduces to, as `Selector[x.type]` by `Node`;
    /// - covariant arguments of a match alias by their own approximations, as
    ///   `Tuple.Concat[A, b.type]` by `Tuple.Concat[A, B]`, invariant ones by wildcards;
    /// - an alias that cannot keep an argument by its right-hand side;
    /// - an abstract `F[x.type]` by `Any`, or `Nothing` where contravariant.
    ///
    /// `None` where the approximation is a range and `v` is 0.
    pub fn avoided_applied(&mut self, u: &mut Universe, t: TypeId, at: At, v: i32) -> Option<TypeId> {
        if let Some(reduced) = u.try_normalize(t).filter(|&r| r != t) {
            return self.avoided(u, reduced, at, v);
        }
        let (tycon, args) = u.applied(t).map(|(tycon, args)| (tycon, args.to_vec()))?;
        let variances = u.tycon_variances(tycon, args.len());
        let v = v as i8;
        let mark = self.mark();
        let mut mapped = Vec::with_capacity(args.len());
        for (a, &pv) in args.into_iter().zip(&variances) {
            let av = u.arg_variance(a, pv, v);
            mapped.push(self.avoided_arg(u, a, at, av)?);
        }

        let dealiased = u.dealias(t);
        let alias = dealiased != t && !matches!(u.ty(dealiased), Type::Match { .. });
        if alias && mapped.iter().any(|a| a.is_range()) {
            self.rollback(mark);
            return self.avoided(u, dealiased, at, i32::from(v));
        }
        match approx::applied(u, Approx::Exact(tycon), &mapped, &variances, v) {
            Approx::Exact(applied) => Some(applied),
            Approx::Range(..) => None,
        }
    }

    /// Avoids `t`, the right-hand side of a refinement by an alias, as `?T` of `S { type St = ?T }` for
    /// `x => Hold(x).e`; `None`, with the constraint as it was, if no single type stands for it.
    pub fn avoided_exactly(&mut self, u: &mut Universe, t: TypeId, at: At) -> Option<TypeId> {
        let mark = self.mark();
        let avoided = self.avoided(u, t, at, 0);
        if avoided.is_none() {
            self.rollback(mark);
        }
        avoided
    }

    /// Avoids prefix `pre` of a class, the values selected on a type kept: `P[?]#inner` for the
    /// `P[a]#inner` of `inner.W[a]` in `[a] => (x: a) => x.asInstanceOf[P[a]].inner.writer`; `None` for a path from
    /// a local value (dotty's `mapOver` of a `NamedType`).
    pub fn avoided_prefix(&mut self, u: &mut Universe, pre: TypeId, at: At, v: i32) -> Option<TypeId> {
        match *u.ty(pre) {
            _ if !self.refers_to_local(u, pre, at, LOCAL_REF_DEPTH) => Some(pre),
            Type::Sym(Some(outer), s) if u.symbol(s).kind.is_term() && !self.is_local_since(u, s, at) => {
                let outer = self.avoided_prefix(u, outer, at, v)?;
                Some(u.intern_type(Type::Sym(Some(outer), s)))
            }
            Type::Sym(_, s) if u.symbol(s).kind.is_term() => None,
            _ => self.avoided(u, pre, at, v),
        }
    }

    /// Argument `a` avoided at variance `v`; at 0 the range of its approximations unless one type
    /// stands for it.
    fn avoided_arg(&mut self, u: &mut Universe, a: TypeId, at: At, v: i8) -> Option<Approx> {
        if let Some((lo, hi)) = u.bounds(a) {
            let lo = self.avoided(u, lo, at, -i32::from(v))?;
            let hi = self.avoided(u, hi, at, i32::from(v))?;
            return Some(Approx::Exact(u.intern_type(Type::Bounds(lo, hi))));
        }
        let mark = self.mark();
        if let Some(exact) = self.avoided(u, a, at, i32::from(v)) {
            return Some(Approx::Exact(exact));
        }
        if v != 0 {
            return None;
        }
        self.rollback(mark);
        let (lo, hi) = (self.avoided(u, a, at, -1)?, self.avoided(u, a, at, 1)?);
        Some(if lo == hi { Approx::Exact(lo) } else { Approx::Range(lo, hi) })
    }
}
