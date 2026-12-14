// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Two types under `&` or `|`, type constructors under a lambda (dotty's `liftIfHK`).

use super::Cmp;
use crate::symbols::higher_kinds::sign_of_either;
use crate::types::{Binder, NameId, Type, TypeId};
use crate::{ANY, FileId, NOTHING};

/// The file of the binders of combined constructors.
const LIFTED: u32 = u32::MAX - 4;

/// `&`, or `|` making a soft union if `.0`.
#[derive(Clone, Copy, PartialEq)]
pub enum Connective {
    And,
    Or(bool),
}

impl Cmp<'_> {
    /// Combines `a` and `b` by `op`; two constructors of as many parameters to a type lambda
    /// of that of their applications, as `[X0] =>> List[X0] | Option[X0]` for `List` and `Option`,
    /// its parameters within the bounds of both (dotty's `liftIfHK`).
    pub fn lift_if_constructors(&mut self, a: TypeId, b: TypeId, op: Connective) -> TypeId {
        let combined = match (self.hk_arity(a), self.hk_arity(b)) {
            (Some(n), Some(m)) if n == m => n,
            _ => return self.balanced(a, b, op),
        };
        let seed = a.0.wrapping_add(u32::from(op == Connective::And) << 31);
        let binder = Binder(FileId(LIFTED), seed.wrapping_mul(0x9e37_79b9) ^ b.0);
        match self.combined_variances(a, b, op) {
            Some(variances) => self.u.declare_lambda_variances(binder, variances),
            None => self.u.declare_structural_lambda(binder),
        }
        let refs: Vec<TypeId> =
            (0..combined as u32).map(|i| self.u.intern_type(Type::Param(binder, i))).collect();
        let (bounds_a, bounds_b) = (self.hk_param_bounds(a, &refs), self.hk_param_bounds(b, &refs));
        let params: Vec<(NameId, TypeId)> = (bounds_a.into_iter().zip(bounds_b).enumerate())
            .map(|(i, (x, y))| (self.u.intern_name(&format!("X{i}")), self.bounds_of_both(x, y)))
            .collect();

        let (applied_a, applied_b) = (self.apply(a, &refs), self.apply(b, &refs));
        let result = match op {
            Connective::And => self.glb(applied_a, applied_b),
            Connective::Or(soft) => self.lub_as(applied_a, applied_b, soft),
        };
        self.u.intern_lambda(binder, &params, result)
    }

    /// Combines the variances type lambdas `a` and `b` declare: those of both for `|`, those of
    /// either for `&`; `None` if one is no type lambda or has structural variances.
    fn combined_variances(&mut self, a: TypeId, b: TypeId, op: Connective) -> Option<Vec<i8>> {
        let (a, b) = (self.u.lambda(a)?.binder, self.u.lambda(b)?.binder);
        let (a, b) = (self.u.declared_variances(a)?, self.u.declared_variances(b)?);
        let combined = a.into_iter().zip(b).map(|(x, y)| match op {
            Connective::And => sign_of_either(x, y),
            Connective::Or(_) if x == y => x,
            Connective::Or(_) => 0,
        });
        Some(combined.collect())
    }

    /// Determines the bounds of the type parameters of constructor `t`, its parameters replaced
    /// by `refs`; `Nothing..Any` for each if they are not known.
    fn hk_param_bounds(&mut self, t: TypeId, refs: &[TypeId]) -> Vec<TypeId> {
        let lambda = match self.u.lambda(t) {
            Some(_) => Some(t),
            None => self.eta_expand(t),
        };
        let Some((binder, params)) = lambda
            .and_then(|l| self.u.lambda(l))
            .filter(|l| l.params.len() == refs.len())
            .map(|l| (l.binder, l.params.to_vec()))
        else {
            return vec![self.u.intern_type(Type::Bounds(NOTHING, ANY)); refs.len()];
        };
        let names: Vec<NameId> = params.iter().map(|&(n, _)| n).collect();
        params.into_iter().map(|(_, b)| self.u.subst(b, binder, &names, refs)).collect()
    }

    /// Intersects bounds `a` and `b`: from the union of the lower to the intersection of the
    /// upper ones (dotty's `TypeBounds.&`).
    fn bounds_of_both(&mut self, a: TypeId, b: TypeId) -> TypeId {
        if a == b {
            return a;
        }
        let (a, b) = (self.u.lambda_bounds(a), self.u.lambda_bounds(b));
        let (Some((lo1, hi1)), Some((lo2, hi2))) = (self.u.bounds(a), self.u.bounds(b)) else { return a };
        let (lo, hi) = (self.lub(lo1, lo2), self.glb(hi1, hi2));
        self.u.intern_type(Type::Bounds(lo, hi))
    }

    /// `a` and `b` combined by `op`, rebalanced if one side has more than one part more than
    /// the other (dotty's `AndType.balanced`, `OrType.balanced`).
    fn balanced(&mut self, a: TypeId, b: TypeId, op: Connective) -> TypeId {
        if let Connective::Or(soft) = op {
            return self.u.union(a, b, soft);
        }
        let mut parts = Vec::new();
        self.flattened(a, &mut parts);
        let left = parts.len();
        self.flattened(b, &mut parts);
        if left.abs_diff(parts.len() - left) <= 1 {
            return self.u.intern_type(Type::And(a, b));
        }
        self.built(&parts)
    }

    fn flattened(&self, t: TypeId, out: &mut Vec<TypeId>) {
        match *self.u.ty(t) {
            Type::And(x, y) => [x, y].into_iter().for_each(|p| self.flattened(p, out)),
            _ => out.push(t),
        }
    }

    fn built(&mut self, parts: &[TypeId]) -> TypeId {
        if let [t] = parts {
            return *t;
        }
        let (x, y) = parts.split_at(parts.len() / 2);
        let (x, y) = (self.built(x), self.built(y));
        self.u.intern_type(Type::And(x, y))
    }
}
