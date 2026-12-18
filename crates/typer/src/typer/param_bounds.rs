// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala

use super::Typer;
use tasty::{ANY, Kind, NOTHING, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Intersects the bounds `bounds` of the `i`th type argument of the pattern's type
    /// constructor `tycon` with those of its type parameter as seen from `tycon`'s prefix: of the
    /// class with type parameters `params` applied to wildcards, else of the type lambda that
    /// `alias` stands for. Bounds of the parameter contained in `bounds` are kept whole but a
    /// Java class's, whose `Nothing` is the one of the typer (dotty's `tparamBounds` and
    /// `TypeBounds.&` of `mapPatternBounds`).
    pub fn with_pattern_param_bounds(
        &mut self,
        (bounds, tycon): (TypeId, TypeId),
        (alias, i): (Option<SymbolId>, usize),
        params: &[SymbolId],
    ) -> TypeId {
        let param = params.get(i).copied();
        let (declared, dependent) = match (alias, param) {
            (Some(c), _) => {
                (self.lambda_param_bounds(c, i).map(|d| self.seen_from_prefix(d, tycon, c)), params)
            }
            (None, Some(p)) => (Some(self.param_info_seen_from_wildcards(p, tycon, params)), &[][..]),
            (None, None) => (None, params),
        };
        let Some(declared) = declared else { return bounds };
        let whole = alias.is_some() || param.is_some_and(|p| !self.is_java_member(p));
        if whole
            && !self.refers_to(declared, dependent)
            && let (Some((lo, hi)), Some((plo, phi))) = (self.u.bounds(bounds), self.u.bounds(declared))
            && self.types().frozen_conforms(lo, plo)
            && self.types().frozen_conforms(phi, hi)
        {
            return declared;
        }
        match alias {
            Some(_) => bounds,
            None => self.intersect_bounds(bounds, declared, dependent),
        }
    }

    /// Replaces in bounds `info` each selection `C[?]#Q` of a parameter of class type `tycon`, one
    /// of `params`, by the type bound for its argument in `bound`, if any: `t <: Ord[t]` for
    /// `case x: Ord[t]` where dotty has `t <: Ord[Ord[?]#T]` (upstream bug 47).
    pub fn with_bound_params(
        &mut self,
        info: TypeId,
        tycon: TypeId,
        params: &[SymbolId],
        bound: &[Option<SymbolId>],
    ) -> TypeId {
        if params.is_empty() {
            return info;
        }
        let empty = self.u.intern_type(Type::Bounds(NOTHING, ANY));
        let applied = self.u.intern_applied(tycon, &vec![empty; params.len()]);
        self.u.map_type(info, &mut |u, t| match *u.ty(t) {
            Type::Sym(Some(pre), q) if pre == applied => {
                let s = bound.get(params.iter().position(|&p| p == q)?).copied().flatten()?;
                Some(u.intern_type(Type::Sym(None, s)))
            }
            _ => None,
        })
    }

    /// Intersects the upper bound of each of `bounds`, found for the types `syms` bound in a
    /// pattern, with its declared one if that refers to `syms`, as `Ord[t]` of `t <: Ord[t]`;
    /// an alias stays as it is.
    pub fn with_own_upper_bounds(
        &mut self,
        bounds: Vec<(TypeId, TypeId)>,
        syms: &[SymbolId],
    ) -> Vec<(TypeId, TypeId)> {
        let any = self.u.defn().any;
        let mut out = Vec::with_capacity(bounds.len());
        for (&s, (lo, hi)) in syms.iter().zip(bounds) {
            let own = self.u.info(s);
            let own = self.u.bounds(own).map(|(_, h)| h).filter(|&h| self.refers_to(h, syms));
            out.push(match own {
                Some(h) if lo != hi && self.u.class_symbol(hi) == Some(any) => (lo, h),
                Some(h) if lo != hi => (lo, self.u.intern_type(Type::And(hi, h))),
                _ => (lo, hi),
            });
        }
        out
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
        let is = |t: &mut Self, x, c| {
            let d = t.u.dealias(x);
            t.u.class_symbol(d) == Some(c) && t.u.sym_of(d).is_none_or(|s| t.u.is_class(s))
        };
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
