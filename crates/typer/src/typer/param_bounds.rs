// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala

use super::Typer;
use tasty::{ANY, Kind, NOTHING, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Intersects the bounds `bounds` of the `i`th type argument of the pattern's type
    /// constructor `tycon` with those of its type parameter as seen from `tycon`'s prefix: of the
    /// class with type parameters `params`, else of the type lambda that `alias` stands for.
    /// Bounds of the parameter contained in `bounds` and referring to no parameter are kept whole
    /// but a Java class's, whose `Nothing` is the one of the typer (dotty's `tparamBounds` and
    /// `TypeBounds.&` of `mapPatternBounds`).
    pub fn with_pattern_param_bounds(
        &mut self,
        (bounds, tycon): (TypeId, TypeId),
        (alias, i): (Option<SymbolId>, usize),
        params: &[SymbolId],
    ) -> TypeId {
        let param = params.get(i).copied();
        let declared = match (alias, param) {
            (Some(c), _) => self.lambda_param_bounds(c, i).map(|d| self.seen_from_prefix(d, tycon, c)),
            (None, Some(p)) => Some(self.param_info_seen_from_wildcards(p, tycon, params.len())),
            (None, None) => None,
        };
        let Some(declared) = declared else { return bounds };
        let whole = alias.is_some() || param.is_some_and(|p| !self.is_java_member(p));
        let params = if alias.is_some() { params } else { &[] };
        if whole
            && !self.refers_to(declared, params)
            && let (Some((lo, hi)), Some((plo, phi))) = (self.u.bounds(bounds), self.u.bounds(declared))
            && self.types().frozen_conforms(lo, plo)
            && self.types().frozen_conforms(phi, hi)
        {
            return declared;
        }
        match alias {
            Some(_) => bounds,
            None => self.intersect_bounds(bounds, declared, params),
        }
    }

    /// Determines the bounds of class type parameter `p` as seen from class type `tycon` applied
    /// to `arity` wildcards, a reference to a parameter of the class as its selection on that
    /// type (dotty's `paramInfoAsSeenFrom` of `tparamBounds`).
    fn param_info_seen_from_wildcards(&mut self, p: SymbolId, tycon: TypeId, arity: usize) -> TypeId {
        self.complete(p);
        let info = self.u.info(p);
        let Some(class) = self.u.symbol(p).owner else { return info };
        let empty = self.u.intern_type(Type::Bounds(NOTHING, ANY));
        let args = self.u.intern_types(&vec![empty; arity]);
        let applied = self.u.intern_type(Type::Applied(tycon, args));
        self.u.as_seen_from(info, applied, class)
    }

    /// Determines type `t` of a member of `c` as seen from the prefix of type constructor `tycon`,
    /// `c` a member of a class.
    fn seen_from_prefix(&mut self, t: TypeId, tycon: TypeId, c: SymbolId) -> TypeId {
        let prefix = match *self.u.ty(tycon) {
            Type::Sym(Some(p), _) | Type::TypeRef(p, _) => p,
            _ => return t,
        };
        match self.u.symbol(c).owner {
            Some(owner) if self.u.symbol(owner).kind == Kind::Class => self.u.as_seen_from(t, prefix, owner),
            _ => t,
        }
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
        let Some(param) = param else { return bounds };
        self.complete(param);
        let info = self.u.info(param);
        self.intersect_bounds(bounds, info, params)
    }

    /// Intersects bounds `bounds` with the parts of parameter bounds `info` that refer to none of
    /// `params`.
    fn intersect_bounds(&mut self, bounds: TypeId, info: TypeId, params: &[SymbolId]) -> TypeId {
        let Some((lo, hi)) = self.u.bounds(bounds) else { return bounds };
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
