// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala

use super::Typer;
use tasty::{ANY, Kind, NOTHING, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Intersects the bounds `bounds` of the `i`th type argument of the pattern's type
    /// constructor `tycon` with those of its type parameter as seen from `tycon`'s prefix: of the
    /// class with type parameters `params`, else of the type lambda that `alias` stands for.
    /// Bounds of the parameter contained in `bounds` are kept whole but a Java class's, whose
    /// `Nothing` is the one of the typer (dotty's `tparamBounds` and `TypeBounds.&` of
    /// `mapPatternBounds`).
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
            (None, Some(p)) => match self.param_info_seen_from_wildcards(p, tycon, params) {
                Some(seen) => (Some(seen), &[][..]),
                None => {
                    let info = self.u.info(p);
                    let owner = self.u.symbol(p).owner.unwrap_or(p);
                    (Some(self.seen_from_prefix(info, tycon, owner)), params)
                }
            },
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

    /// Determines the bounds of class type parameter `p`, one of `params`, as seen from class
    /// type `tycon` applied to wildcards, a reference to a parameter of the class as its
    /// selection on that type (dotty's `paramInfoAsSeenFrom` of `tparamBounds`); `None` where
    /// dotty would approximate such a selection by its bounds: one of another parameter in an
    /// invariant position, as `B` in `A <: Box[B]`, or of any in a contravariant one.
    fn param_info_seen_from_wildcards(
        &mut self,
        p: SymbolId,
        tycon: TypeId,
        params: &[SymbolId],
    ) -> Option<TypeId> {
        self.complete(p);
        let info = self.u.info(p);
        let class = self.u.symbol(p).owner?;
        let empty = self.u.intern_type(Type::Bounds(NOTHING, ANY));
        let args = self.u.intern_types(&vec![empty; params.len()]);
        let applied = self.u.intern_type(Type::Applied(tycon, args));
        let seen = self.u.as_seen_from(info, applied, class);
        self.selects_kept(seen, params, (p, applied), 1).then_some(seen)
    }

    /// Whether each reference in `t`, at variance `variance`, to one of the parameters `params`
    /// is a selection on `applied` that dotty keeps: in a covariant position, or of `p` in an
    /// invariant one.
    fn selects_kept(
        &mut self,
        t: TypeId,
        params: &[SymbolId],
        (p, applied): (SymbolId, TypeId),
        variance: i32,
    ) -> bool {
        if !self.refers_to(t, params) {
            return true;
        }
        let kept = (p, applied);
        match *self.u.ty(t) {
            Type::Sym(Some(pre), q) if params.contains(&q) => {
                pre == applied && (variance > 0 || (variance == 0 && q == p))
            }
            Type::Bounds(lo, hi) => {
                self.selects_kept(lo, params, kept, -variance)
                    && self.selects_kept(hi, params, kept, variance)
            }
            Type::And(a, b) | Type::Or(a, b, _) => {
                self.selects_kept(a, params, kept, variance) && self.selects_kept(b, params, kept, variance)
            }
            Type::Applied(tycon, args) => {
                let Some(c) = self.u.class_symbol(tycon) else { return false };
                let tparams = self.u.type_params(c);
                let args = self.u.types_of(args).to_vec();
                args.into_iter().enumerate().all(|(i, a)| {
                    let v = tparams.get(i).map_or(0, |&q| self.u.symbol(q).variance());
                    self.selects_kept(a, params, kept, variance * v)
                })
            }
            _ => false,
        }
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
