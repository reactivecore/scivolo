// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Terms selected on a prefix that is not a path, approximated by ranges (dotty's `toPrefix` of
//! `AsSeenFromMap` with an illegal prefix).

use super::Subst;
use crate::approx::Approx;
use crate::symbols::{SymbolId, Universe};
use crate::types::{Type, TypeId};

impl Universe {
    /// Approximates `t` at variance `v`, a type seen from `prefix`, a type that is not a path:
    /// each term `prefix.x` stands for the types between `Nothing` and `prefix.x`, so a type
    /// member `prefix.x.T` without alias becomes the range of its bounds, as `C.tail.Append[X]`
    /// the range up to `ColumnSet` for `tail` of a type variable bounded by `ColumnSet`, whose
    /// `Append` is abstract (dotty's `AsSeenFromMap` with `tryWiden`). `t` itself if it selects
    /// no term on `prefix` or `prefix` is a path.
    pub fn terms_approximated(&mut self, t: TypeId, prefix: TypeId, v: i8) -> Approx {
        if !self.is_unstable_prefix(prefix) || !self.selects_term_on(t, prefix) {
            return Approx::Exact(t);
        }
        let s = Subst { class: None, args: &[], unstable: Some(prefix) };
        self.approximated(t, v, s)
    }

    /// Determines the info of type alias member `seen`, `= x` or type lambda `[X] =>> x`, seen
    /// from `prefix`, a type that is not a path, when `x` selects a term on `prefix` that
    /// `singletons_for_terms_of` keeps and `terms_approximated` turns into a range: the bounds of
    /// that range, as `[X] =>> >: Nothing <: Cons[A, ? <: ColumnSet]` for `Append` of
    /// `Cons[A, That]` with `That` a type variable (dotty's `derivedAlias` of a range); `seen`
    /// otherwise.
    pub fn alias_info_seen_from_unstable(&mut self, seen: TypeId, prefix: TypeId) -> TypeId {
        let x = self.type_alias(seen).unwrap_or(seen);
        let (body, lambda) = match *self.ty(x) {
            Type::Lambda { binder, params, result } => (result, Some((binder, params))),
            _ if x == seen => return seen,
            _ => (x, None),
        };
        if self.bounds(body).is_some()
            || !self.is_unstable_prefix(prefix)
            || !self.selects_term_on(body, prefix)
        {
            return seen;
        }

        let body = self.singletons_for_terms_of(body, prefix);
        let Approx::Range(lo, hi) = self.terms_approximated(body, prefix, 0) else { return seen };
        let bounds = self.intern_type(Type::Bounds(lo, hi));
        match lambda {
            Some((binder, params)) => self.intern_type(Type::Lambda { binder, params, result: bounds }),
            None => bounds,
        }
    }

    /// Determines the upper bound of type alias member `s` of a type lambda, referred to by `t` on
    /// a prefix that is not a path, when `alias_info_seen_from_unstable` approximates it: the
    /// lambda of the bound's upper end, as `[X] =>> Cons[A, ? <: ColumnSet]`.
    pub fn approximated_alias_upper(&mut self, t: TypeId, s: SymbolId) -> Option<TypeId> {
        let Type::Sym(Some(p), _) = *self.ty(t) else { return None };
        if !self.is_unstable_prefix(p) {
            return None;
        }
        let info = self.member_info(p, s);
        let Type::Lambda { binder, params, result } = *self.ty(info) else { return None };
        let (_, hi) = self.bounds(result)?;
        Some(self.intern_type(Type::Lambda { binder, params, result: hi }))
    }

    /// Whether prefix `t`, its annotations dropped, is no path: neither a term reference, `this`,
    /// a skolem nor a package (dotty's `isLegalPrefix` failing), as the class type `Cons[A, B]`.
    pub fn is_unstable_prefix(&mut self, t: TypeId) -> bool {
        if let Type::Annotated(inner, _) = *self.ty(t) {
            return self.is_unstable_prefix(inner);
        }
        let package =
            matches!(self.ty(t), Type::Package(_) | Type::PackageName(_) | Type::NoPrefix | Type::RecThis(_));
        !package && self.widen_once(t).is_none()
    }

    /// Whether `t` selects a term on `prefix`.
    fn selects_term_on(&self, t: TypeId, prefix: TypeId) -> bool {
        self.any_part(t, &mut |u, x| u.is_term_on(x, prefix))
    }

    /// Whether reference `t` with prefix `p` selects a term on the prefix that `s` approximates.
    pub fn selects_on_unstable(&self, t: TypeId, p: TypeId, s: Subst<'_>) -> bool {
        s.unstable == Some(p) && self.is_term_on(t, p)
    }

    /// Whether `t` is a term selected on `prefix`.
    fn is_term_on(&self, t: TypeId, prefix: TypeId) -> bool {
        match *self.ty(t) {
            Type::Sym(Some(p), s) => p == prefix && self.symbol(s).kind.is_term(),
            Type::TermRef(p, _) => p == prefix,
            _ => false,
        }
    }
}
