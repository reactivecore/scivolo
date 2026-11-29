// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Variances.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//   compiler/src/dotty/tools/dotc/core/TypeApplications.scala
//! Type constructors that are type lambdas: whether a constructor is one, and the variances of
//! a lambda's parameters, declared or those of their occurrences in its body (dotty's
//! `setStructuralVariances`), as flags: covariant 1, contravariant 2, both (bivariant) 3,
//! invariant 0.

use super::{Kind, Universe};
use crate::{Binder, NameId, Type, TypeId};

impl Universe {
    /// Whether type constructor `t` is a type lambda, an application reducing to one or an
    /// abstract type bounded by one, and not a match alias (dotty's `isLambdaSub &&
    /// !isMatchAlias`); not a named alias, which dotty reduces on application.
    pub fn is_lambda_sub(&mut self, t: TypeId) -> bool {
        match *self.ty(t) {
            Type::Lambda { result, .. } => !matches!(self.ty(result), Type::Match { .. }),
            Type::Applied(..) => {
                let d = self.dealias(t);
                d != t && self.lambda(d).is_some() && self.is_lambda_sub(d)
            }
            Type::Sym(..) | Type::TypeRef(..) => {
                if self.referenced_alias(t).is_some() {
                    return false;
                }
                let Some(s) = self.referenced(t) else { return false };
                if !matches!(self.symbol(s).kind, Kind::Type | Kind::TypeParam) {
                    return false;
                }
                let info = self.info(s);
                if let Type::Lambda { result, .. } = *self.ty(info) {
                    return matches!(self.ty(result), Type::Bounds(..));
                }
                self.bounds(info).is_some_and(|(_, hi)| hi != t && self.is_lambda_sub(hi))
            }
            _ => false,
        }
    }

    /// The variance signs of the `n` type parameters of `tycon`, invariant where unknown: those
    /// of the type lambda an alias or application stands for, else those declared; bivariant
    /// counts as covariant (dotty's `paramVarianceSign`).
    pub fn tycon_variances(&mut self, tycon: TypeId, n: usize) -> Vec<i8> {
        let lambda = match *self.ty(tycon) {
            Type::Lambda { .. } => Some(tycon),
            Type::Applied(..) => Some(self.dealias(tycon)),
            _ => self.referenced_alias(tycon),
        };
        let signs = match lambda.and_then(|l| self.lambda_variance_flags(l, &[])) {
            Some(found) => found.into_iter().map(|f| [0, 1, -1, 1][f as usize]).collect(),
            None => self.constructor_variances(tycon),
        };
        if signs.len() == n { signs } else { vec![0; n] }
    }

    /// The variances of the parameters of type lambda `t`; bivariant for a lambda of `pending`,
    /// whose variances are being computed.
    pub fn lambda_variance_flags(&mut self, t: TypeId, pending: &[Binder]) -> Option<Vec<i32>> {
        let l = self.lambda(t)?;
        let (binder, params, result) = (l.binder, l.params.to_vec(), l.result);
        if let Some(declared) = self.declared_variances(binder).filter(|v| v.len() == params.len()) {
            return Some(declared.into_iter().map(flags).collect());
        }
        if pending.contains(&binder) {
            return Some(vec![3; params.len()]);
        }
        let pending = [pending, &[binder]].concat();
        let mut narrowing = Narrowing { binder, found: vec![3; params.len()], params, pending };
        narrowing.go(self, result, 1);
        Some(narrowing.found)
    }
}

fn flags(sign: i8) -> i32 {
    match sign {
        1 => 1,
        -1 => 2,
        _ => 0,
    }
}

/// The variances of the parameters of a type lambda, narrowed by their occurrences.
struct Narrowing {
    binder: Binder,
    params: Vec<(NameId, TypeId)>,
    found: Vec<i32>,
    pending: Vec<Binder>,
}

impl Narrowing {
    /// Narrows the variances by the occurrences in `t`, at variance `v`.
    fn go(&mut self, u: &mut Universe, t: TypeId, v: i8) {
        if let Some(i) = self.param(u, t) {
            if let Some(f) = self.found.get_mut(i) {
                *f &= flags(v);
            }
            return;
        }
        match *u.ty(t) {
            Type::Sym(Some(prefix), _) | Type::TypeRef(prefix, _) | Type::TermRef(prefix, _) => {
                self.go(u, prefix, v.max(0))
            }
            Type::Applied(tycon, args) => {
                self.go(u, tycon, v);
                let n = u.types_of(args).len();
                let signs = self.tycon_variances(u, tycon, n);
                for (i, s) in signs.into_iter().enumerate() {
                    let arg = u.types_of(args)[i];
                    let bounds = matches!(u.ty(arg), Type::Bounds(..) | Type::Wildcard(_));
                    self.go(u, arg, if bounds { v } else { v * s });
                }
            }
            Type::Bounds(lo, hi) => {
                self.go(u, lo, -v);
                self.go(u, hi, v);
            }
            Type::Alias(a) => self.go(u, a, 0),
            Type::Wildcard(Some(b)) | Type::ByName(b) | Type::Annotated(b, _) | Type::Rec(_, b) => {
                self.go(u, b, v)
            }
            Type::And(a, b) | Type::Or(a, b, _) | Type::Refined(a, _, b) => {
                self.go(u, a, v);
                self.go(u, b, v);
            }
            Type::Method { params, result, .. }
            | Type::Poly { params, result, .. }
            | Type::Lambda { params, result, .. } => {
                let case = matches!(u.ty(result), Type::MatchCase(..));
                for i in 0..u.params_of(params).len() {
                    let p = u.params_of(params)[i].1;
                    self.go(u, p, if case { 0 } else { -v });
                }
                self.go(u, result, v);
            }
            Type::Match { bound, scrutinee, cases } => {
                self.go(u, bound, v);
                self.go(u, scrutinee, 0);
                for i in 0..u.types_of(cases).len() {
                    let c = u.types_of(cases)[i];
                    self.go(u, c, v);
                }
            }
            Type::MatchCase(pattern, body) => {
                self.go(u, pattern, 0);
                self.go(u, body, v);
            }
            _ => {}
        }
    }

    /// The index of the parameter `t` refers to, if it refers to one; a lambda read from TASTy
    /// refers to its parameters by name.
    fn param(&self, u: &Universe, t: TypeId) -> Option<usize> {
        match *u.ty(t) {
            Type::Param(b, i) if b == self.binder => Some(i as usize),
            Type::Local(b, n) if b.0 == self.binder.0 => self.params.iter().position(|&(m, _)| m == n),
            _ => None,
        }
    }

    /// The variance signs of the `n` type parameters of `tycon`, invariant where unknown: those of
    /// the type lambda bounding a parameter of the lambda or an alias stands for, else those
    /// declared.
    fn tycon_variances(&self, u: &mut Universe, tycon: TypeId, n: usize) -> Vec<i8> {
        let lambda = match self.param(u, tycon) {
            Some(i) => self.params.get(i).map(|&(_, p)| upper(u, p)),
            None => u.referenced_alias(tycon),
        };
        let signs = match lambda.and_then(|l| u.lambda_variance_flags(l, &self.pending)) {
            Some(found) => found.into_iter().map(|f| [0, 1, -1, 1][f as usize]).collect(),
            None => u.constructor_variances(tycon),
        };
        if signs.len() == n { signs } else { vec![0; n] }
    }
}

/// The upper bound of bounds `t`, else `t`.
fn upper(u: &Universe, t: TypeId) -> TypeId {
    u.bounds(t).map_or(t, |(_, hi)| hi)
}
