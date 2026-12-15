// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Class types disjoint through the arguments of a common base class (dotty's
//! `existsCommonBaseTypeWithDisjointArguments` and `provablyDisjointTypeArgs`).

use super::super::Cmp;
use super::disjoint::Pending;
use crate::tags::{CASE, CASEaccessor};
use crate::types::{Type, TypeId};
use crate::{Kind, NOTHING, SymbolId};

impl Cmp<'_> {
    pub fn common_base_with_disjoint_args(
        &mut self,
        x: TypeId,
        y: TypeId,
        (c1, c2): (SymbolId, SymbolId),
        pending: &mut Pending,
    ) -> bool {
        if !self.args_match(x, c1) || !self.args_match(y, c2) {
            return false;
        }
        pending.insert((x, y));
        let lin2 = self.u.linearization(c2);
        let common: Vec<SymbolId> =
            self.u.linearization(c1).into_iter().filter(|b| lin2.contains(b)).collect();
        let mut result = false;
        for &base in &common {
            let ancestor = common.iter().any(|&o| o != base && self.u.may_derive_from(o, base));
            if !ancestor && self.base_with_disjoint_args(x, y, base, pending) {
                result = true;
                break;
            }
        }
        pending.remove(&(x, y));
        result
    }

    /// Whether `t` passes class `c` as many arguments as it takes.
    fn args_match(&mut self, t: TypeId, c: SymbolId) -> bool {
        let n = self.u.applied(t).map_or(0, |(_, args)| args.len());
        self.u.type_params(c).len() == n
    }

    fn base_with_disjoint_args(
        &mut self,
        x: TypeId,
        y: TypeId,
        base: SymbolId,
        pending: &mut Pending,
    ) -> bool {
        let params = self.u.type_params(base);
        if params.is_empty() {
            return false;
        }
        let (Some(b1), Some(b2)) = (self.u.base_type(x, base), self.u.base_type(y, base)) else {
            return false;
        };
        let (Some((_, args1)), Some((_, args2))) = (self.u.applied(b1), self.u.applied(b2)) else {
            return false;
        };
        let (args1, args2) = (args1.to_vec(), args2.to_vec());
        let variances = self.u.variances(base);
        for (i, (&a1, &a2)) in args1.iter().zip(&args2).enumerate() {
            let disjoint = match variances.get(i).copied().unwrap_or(0) {
                v if v > 0 => self.disjoint_in(a1, a2, pending) && self.param_is_field(base, params[i]),
                v if v < 0 => false,
                _ => {
                    self.disjoint_in(a1, a2, pending)
                        && (self.param_is_field(base, params[i])
                            || self.cannot_be_nothing(a1)
                            || self.cannot_be_nothing(a2))
                }
            };
            if disjoint {
                return true;
            }
        }
        false
    }

    /// Whether type parameter `p` of class `c` is the type of one of its case class fields, or
    /// `c` is a pair class (dotty's `typeparamCorrespondsToField`).
    fn param_is_field(&mut self, c: SymbolId, p: SymbolId) -> bool {
        if self.u.full_name(c) == crate::defn::PAIR {
            return true;
        }
        if !self.u.symbol(c).flags.has(CASE) {
            return false;
        }
        let fields: Vec<SymbolId> = self
            .u
            .symbol(c)
            .decls
            .iter()
            .copied()
            .filter(|&d| self.u.symbol(d).kind.is_term() && self.u.symbol(d).flags.has(CASEaccessor))
            .collect();
        fields.into_iter().any(|f| {
            let info = self.u.info(f);
            self.u.sym_of(info) == Some(p)
        })
    }

    /// Whether `t`'s lower bound is not `Nothing`, that of a type variable, as a capture, in the
    /// constraint (dotty's `cannotBeNothing` of a `TypeParamRef`).
    fn cannot_be_nothing(&mut self, t: TypeId) -> bool {
        if let Type::Var(v) = *self.u.ty(t)
            && self.vars.instance(v).is_none()
        {
            let (lo, _) = self.vars.bounds(v);
            return !self.recur_frozen(lo, NOTHING);
        }
        if let Some(s) = self.named(t).and_then(|n| n.sym)
            && self.u.symbol(s).kind == Kind::TypeParam
        {
            let info = self.u.info(s);
            return self.cannot_be_nothing(info);
        }
        let lo = match self.arg_bounds(t) {
            Some((lo, _)) => lo,
            None => t,
        };
        !self.recur_frozen(lo, NOTHING)
    }
}
