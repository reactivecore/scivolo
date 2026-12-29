// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Class members against the refinement they are to implement (dotty's `qualifies` and `sigsOK`
//! of `hasMatchingMember`).

use super::Cmp;
use crate::tags::MUTABLE;
use crate::types::{Type, TypeId};
use crate::{Kind, SymbolId};

/// The full name of the marker trait of `Selectable`s that dispatch without parameter types.
const WITHOUT_PRECISE_PARAMETER_TYPES: &str = "scala.Selectable$.WithoutPreciseParameterTypes";

impl Cmp<'_> {
    /// Determines how info `have` of member `m` compares with refinement info `want`: `=> T` for a
    /// `def` without parameters, for a `var` and for a `val` against `{ def x: T }`.
    pub fn member_as_expr(&mut self, m: SymbolId, have: TypeId, want: TypeId) -> TypeId {
        if matches!(
            self.u.ty(have),
            Type::Method { .. }
                | Type::Poly { .. }
                | Type::ByName(_)
                | Type::Bounds(..)
                | Type::Alias(_)
                | Type::Lambda { .. }
        ) {
            return have;
        }
        let s = self.u.symbol(m);
        if !matches!(self.u.ty(want), Type::ByName(_)) && s.kind != Kind::Def && !s.flags.has(MUTABLE) {
            return have;
        }
        self.u.intern_type(Type::ByName(have))
    }

    /// Determines whether method `m`, of info `have`, may implement the method the last refinement
    /// of `refined` declares: in a bound or self type, if the refined type's class has a member of
    /// that name, so no reflection is needed, or dispatches without parameter types, or if `m` as
    /// declared (`have` for a refinement, `m` `None`) has the parameter signature of the
    /// refinement.
    pub fn signatures_ok(&mut self, m: Option<SymbolId>, have: TypeId, refined: TypeId) -> bool {
        let Type::Refined(_, name, want) = *self.u.ty(refined) else { return true };
        let (Type::Method { .. }, Type::Method { .. }) = (*self.u.ty(have), *self.u.ty(want)) else {
            return true;
        };
        if self.u.checks_bounds_or_self_type() {
            return true;
        }
        if let Some(class) = self.refined_class(refined)
            && (!self.u.member(class, name).is_empty()
                || self
                    .u
                    .linearization(class)
                    .iter()
                    .any(|&b| self.u.full_name(b) == WITHOUT_PRECISE_PARAMETER_TYPES))
        {
            return true;
        }
        let mut declared = m.map_or(have, |m| self.u.info(m));
        if let Type::Poly { result, .. } = *self.u.ty(declared) {
            declared = result;
        }
        let scala2 = m.is_some_and(|m| self.u.erased_as_scala2(m));
        self.consistent_params((declared, scala2), want)
    }

    /// Tells whether method types `a`, erased as Scala 2 erases if `scala2`, and `b` have the same
    /// numbers of type parameters and the same erased parameters, as `[A <: Seq[Int]](x: A): A` and
    /// `[A >: Null <: Seq[Int]](x: A): Any` have, not `[A](x: A): A` and `[A <: Int](x: A): A`; a
    /// parameter of an open type variable fits any (dotty's `Signature.consistentParams`).
    pub fn consistent_params(&mut self, (a, scala2): (TypeId, bool), b: TypeId) -> bool {
        let (a, b) = (self.instantiated(a), self.instantiated(b));
        match (self.u.info_signature(a, scala2), self.u.info_signature(b, false)) {
            (Some((p1, _)), Some((p2, _))) => {
                let (open1, open2) = (self.open_params(a), self.open_params(b));
                p1.len() == p2.len() && (0..p1.len()).all(|i| p1[i] == p2[i] || open1[i] || open2[i])
            }
            _ => false,
        }
    }

    /// Tells for each part of the parameter signature of method type `t` whether it is open: a
    /// parameter of an open type variable or a wildcard, of a type parameter bounded by one, or an
    /// array of one (dotty's `tpnme.Uninstantiated`, consistent with any part).
    fn open_params(&mut self, mut t: TypeId) -> Vec<bool> {
        let (mut open, mut bounds) = (Vec::new(), Vec::new());
        loop {
            match *self.u.ty(t) {
                Type::Poly { binder, params, result } => {
                    bounds.push((binder, self.u.params_of(params).iter().map(|&(_, b)| b).collect()));
                    open.push(false);
                    t = result;
                }
                Type::Method { params, result, .. } => {
                    for (_, p) in self.u.params_of(params).to_vec() {
                        if !self.u.is_erased_param(p) {
                            let p = self.u.upper_bound(p, &bounds);
                            open.push(self.is_open(p));
                        }
                    }
                    t = result;
                }
                _ => return open,
            }
        }
    }

    /// Tells whether `t` is a type variable or a wildcard, or an array of one.
    fn is_open(&mut self, t: TypeId) -> bool {
        let t = self.u.dealias(t);
        match *self.u.ty(t) {
            Type::Var(_) | Type::Wildcard(_) => true,
            Type::Annotated(inner, _) => self.is_open(inner),
            _ => match self.u.applied(t).map(|(tycon, args)| (tycon, args.to_vec())) {
                Some((tycon, args)) if self.u.var(tycon).is_some() => !args.is_empty(),
                Some((_, args)) => self.u.is_array(t) && args.iter().all(|&a| self.is_open(a)),
                None => false,
            },
        }
    }

    /// The class under the refinements of `t`, also those an alias stands for (dotty's
    /// `underlyingClassRef(refinementOK = true)`).
    fn refined_class(&mut self, mut t: TypeId) -> Option<SymbolId> {
        loop {
            t = self.u.dealias(t);
            match *self.u.ty(t) {
                Type::Refined(inner, ..) | Type::Rec(_, inner) | Type::Annotated(inner, _) => t = inner,
                _ => return self.u.class_symbol(t),
            }
        }
    }
}
