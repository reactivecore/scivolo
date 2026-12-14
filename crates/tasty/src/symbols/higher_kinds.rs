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
            Some(found) => found.into_iter().map(sign).collect(),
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

/// The sign of variance flags `flags`, bivariant as covariant (dotty's `varianceSign`).
pub fn sign(flags: i32) -> i8 {
    match flags {
        1 | 3 => 1,
        2 => -1,
        _ => 0,
    }
}

/// Combines variance signs `a` and `b` of a parameter declared with both, as the `X` of `G` in
/// `{ type G[+X] } { type G[X] }`: that of either, covariant for `+` and `-` (dotty's `Variance.|`).
pub fn sign_of_either(a: i8, b: i8) -> i8 {
    match (a, b) {
        (0, sign) | (sign, 0) => sign,
        _ => a.max(b),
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
        let signs = match *u.ty(t) {
            Type::Applied(tycon, args) => self.tycon_variances(u, tycon, u.types_of(args).len()),
            Type::Flexible(_) | Type::Skolem(..) | Type::Super(..) => return,
            _ => Vec::new(),
        };
        u.fold_over_args(t, v, &signs, &mut |u, x, v| self.go(u, x, v));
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
            Some(found) => found.into_iter().map(sign).collect(),
            None => u.constructor_variances(tycon),
        };
        if signs.len() == n { signs } else { vec![0; n] }
    }
}

/// The upper bound of bounds `t`, else `t`.
fn upper(u: &Universe, t: TypeId) -> TypeId {
    u.bounds(t).map_or(t, |(_, hi)| hi)
}
