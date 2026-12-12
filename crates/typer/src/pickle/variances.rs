// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreePickler.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The bounds of a type lambda and the variances after them (dotty's `boundsFromParams`,
//! `pickleVariances`).

use super::{Refusal, TreePickler};
use tasty::tags::{CONTRAVARIANT, COVARIANT, LAMBDAtpt, STABLE, TYPEBOUNDStpt};
use tasty::{Binder, Type, TypeId};

impl TreePickler<'_> {
    /// Distributes type lambda `info` over the bounds it yields, as a higher-kinded abstract type
    /// member's info such as `type F[X] <: List[X]` of a refinement read from TASTy is pickled:
    /// `[X] =>> (L .. H)` becomes `([X] =>> L) .. ([X] =>> H)`, a lower bound `Nothing` kept
    /// (dotty's `HKTypeLambda.boundsFromParams`); another type is returned as it is.
    pub fn bounds_from_params(&mut self, info: TypeId) -> TypeId {
        let Type::Lambda { binder, params, result } = *self.u.ty(info) else { return info };
        let Type::Bounds(lo, hi) = *self.u.ty(result) else { return info };
        let params = self.u.params_of(params).to_vec();
        let nothing = self.u.referenced(lo) == Some(self.u.defn().nothing) || self.u.is_nothing_ref(lo);
        let lo = if nothing { lo } else { self.u.intern_lambda(binder, &params, lo) };
        let hi = self.u.intern_lambda(binder, &params, hi);
        self.u.intern_type(Type::Bounds(lo, hi))
    }

    /// The variances type lambda `hi`, the upper bound of bounds if `bounds` else an alias,
    /// declares; none for another type or a lambda whose variances are structural.
    pub fn variances(&self, hi: TypeId, bounds: bool) -> Result<Vec<i8>, Refusal> {
        let Some(binder) = self.u.lambda(hi).map(|l| l.binder) else { return Ok(Vec::new()) };
        match self.u.declared_variances(binder) {
            Some(v) => Ok(v),
            None if self.u.is_structural_lambda(binder) || self.is_alias_lambda_tree(binder) => {
                Ok(Vec::new())
            }
            None if bounds || self.u.is_file_binder(binder) => {
                Err("bounds of a type lambda, whose variances are not known".into())
            }
            None => Ok(Vec::new()),
        }
    }

    /// Tells whether `binder` is a `LAMBDAtpt` of a TASTy file over a type other than bounds, such
    /// as the alias `type F[K] = List[K]` of a refinement: dotty's `LambdaTypeTree` types it as a
    /// lambda whose variances are structural (`HKTypeLambda.fromParams`).
    fn is_alias_lambda_tree(&self, binder: Binder) -> bool {
        if !self.u.is_file_binder(binder) {
            return false;
        }
        let (ast, _) = self.u.file(binder.0);
        let Some(id) = ast.at(binder.1) else { return false };
        let body = ast.kids(id).last().map(|&b| ast.tag(ast.deref(b)));
        ast.tag(id) == LAMBDAtpt && body.is_some_and(|tag| tag != TYPEBOUNDStpt)
    }

    /// Writes `variances`, +1, -1 or 0 each.
    pub fn write_variances(&mut self, variances: &[i8]) {
        for &v in variances {
            self.byte(match v {
                1 => COVARIANT,
                -1 => CONTRAVARIANT,
                _ => STABLE,
            });
        }
    }
}
