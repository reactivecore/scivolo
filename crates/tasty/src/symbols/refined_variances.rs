// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeApplications.scala
//! The variances a refinement declares for a higher-kinded type member.

use super::{Kind, Universe};
use crate::{Type, TypeId};

impl Universe {
    /// Determines the variance signs of the type parameters of type member `t`, whose own ones are
    /// `own`: those a refinement of its prefix declares, as `+` for `t.G` with
    /// `t: { type G[+X] }`, where the refinement leaves one invariant its own (dotty's
    /// `typeParams` of the member's info).
    pub fn with_refined_variances(&mut self, t: TypeId, own: Vec<i8>) -> Vec<i8> {
        let (prefix, name) = match *self.ty(t) {
            Type::TypeRef(p, n) => (p, n),
            Type::Sym(Some(p), s) if self.symbol(s).kind == Kind::Type => (p, self.interned_name(s)),
            _ => return own,
        };
        let Some(info) = self.refinement_named(prefix, name) else { return own };
        let lambda = match *self.ty(info) {
            Type::Alias(t) | Type::Bounds(_, t) => t,
            _ => return own,
        };
        let Some(refined) = self.lambda_variance_flags(lambda, &[]) else { return own };

        refined
            .into_iter()
            .enumerate()
            .map(|(i, flag)| match super::higher_kinds::sign(flag) {
                0 => own.get(i).copied().unwrap_or(0),
                sign => sign,
            })
            .collect()
    }
}
