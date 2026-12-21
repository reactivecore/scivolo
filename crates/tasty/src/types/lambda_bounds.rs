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
        let nothing = self.is_nothing(lo);
        let lo = if nothing { lo } else { self.intern_lambda(binder, &params, lo) };
        let hi = self.intern_lambda(binder, &params, hi);
        self.intern_type(Type::Bounds(lo, hi))
    }

    /// Determines whether lower bound `lo` is `Nothing`, an alias of it or a type lambda to it, as
    /// `[X] =>> Nothing`; not a type bounded by it, as `P[X]` for `type P[X] <: Nothing`.
    pub fn is_nothing_bound(&mut self, lo: TypeId) -> bool {
        let mut body = lo;
        while let Type::Lambda { result, .. } = *self.ty(body) {
            body = result;
        }
        self.is_nothing(body)
    }

    /// Determines whether `t` refers to `Nothing` or an alias of it, also as TASTy names it.
    pub fn is_nothing(&mut self, t: TypeId) -> bool {
        self.referenced(t) == Some(self.defn().nothing) || self.is_nothing_ref(t)
    }
}
