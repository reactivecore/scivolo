// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala

use super::Typer;
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Intersects bounds `bounds` with those of type parameter `param` that refer to none of
    /// `params`, a bound conforming to the other kept alone (dotty's `glb` and `lub` of
    /// `captureWildcards` and `mapPatternBounds`).
    pub fn with_param_bounds(
        &mut self,
        bounds: TypeId,
        param: Option<SymbolId>,
        params: &[SymbolId],
    ) -> TypeId {
        let (Some(param), Some((lo, hi))) = (param, self.u.bounds(bounds)) else {
            return bounds;
        };
        self.complete(param);
        let info = self.u.info(param);
        let Some((plo, phi)) = self.u.bounds(info) else { return bounds };
        let b = self.u.defn();
        let (any, nothing) = (b.any, b.nothing);
        let independent = |t: &mut Self, x| !t.refers_to(x, params);
        let is = |t: &mut Self, x, c| t.u.class_symbol(x) == Some(c);
        let hi = match (is(self, hi, any), is(self, phi, any) || !independent(self, phi)) {
            (_, true) => hi,
            _ if hi == phi => hi,
            (true, false) => phi,
            _ if self.types().frozen_conforms(hi, phi) => hi,
            _ if self.types().frozen_conforms(phi, hi) => phi,
            _ => self.u.intern_type(Type::And(hi, phi)),
        };
        let lo = match (is(self, lo, nothing), is(self, plo, nothing) || !independent(self, plo)) {
            (_, true) => lo,
            _ if lo == plo => lo,
            (true, false) => plo,
            _ if self.types().frozen_conforms(plo, lo) => lo,
            _ if self.types().frozen_conforms(lo, plo) => plo,
            _ => self.u.intern_type(Type::Or(lo, plo, false)),
        };
        self.u.intern_type(Type::Bounds(lo, hi))
    }
}
