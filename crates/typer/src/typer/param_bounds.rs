// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala

use super::Typer;
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Intersects the bounds `bounds` of the `i`th type argument of a pattern's type constructor
    /// with those of its type parameter: of the class with type parameters `params`, else of the
    /// type lambda that `alias` stands for. Bounds of the parameter contained in `bounds` and
    /// referring to no parameter are kept whole but a Java class's, whose `Nothing` is the one of
    /// the typer (dotty's `TypeBounds.&` of `mapPatternBounds`).
    pub fn with_pattern_param_bounds(
        &mut self,
        bounds: TypeId,
        (alias, i): (Option<SymbolId>, usize),
        params: &[SymbolId],
    ) -> TypeId {
        let param = params.get(i).copied();
        let declared = match (alias, param) {
            (Some(c), _) => self.lambda_param_bounds(c, i),
            (None, Some(p)) if !self.is_java_member(p) => {
                self.complete(p);
                Some(self.u.info(p)).filter(|&info| !self.refers_to(info, params))
            }
            (None, _) => None,
        };
        if let (Some(declared), Some((lo, hi))) = (declared, self.u.bounds(bounds))
            && let Some((plo, phi)) = self.u.bounds(declared)
            && self.types().frozen_conforms(lo, plo)
            && self.types().frozen_conforms(phi, hi)
        {
            return declared;
        }
        self.with_param_bounds(bounds, param, params)
    }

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
