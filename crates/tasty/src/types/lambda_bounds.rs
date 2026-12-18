// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala

use super::{Type, TypeId};
use crate::Universe;

impl Universe {
    /// Distributes type lambda `info` over the bounds it yields, as the info of a higher-kinded
    /// type parameter or abstract type member such as `F[_]` or `type F[X] <: List[X]` read from
    /// TASTy is formed: `[X] =>> (L .. H)` becomes `([X] =>> L) .. ([X] =>> H)`, a lower bound
    /// `Nothing` kept (dotty's `HKTypeLambda.boundsFromParams`); another type is returned as it is.
    pub fn bounds_from_params(&mut self, info: TypeId) -> TypeId {
        let Type::Lambda { binder, params, result } = *self.ty(info) else { return info };
        let Type::Bounds(lo, hi) = *self.ty(result) else { return info };
        let params = self.params_of(params).to_vec();
        let nothing = self.referenced(lo) == Some(self.defn().nothing) || self.is_nothing_ref(lo);
        let lo = if nothing { lo } else { self.intern_lambda(binder, &params, lo) };
        let hi = self.intern_lambda(binder, &params, hi);
        self.intern_type(Type::Bounds(lo, hi))
    }
}
