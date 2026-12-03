// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//! The bounds the arguments of an applied type tree are checked against.

use super::Typer;
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

impl Typer<'_> {
    /// Gives the bounds of the type parameters of `tycon`, instantiated with `args`, as seen from
    /// the prefix of `tycon` (dotty's `paramInfoAsSeenFrom`), the upper bound `Object` of a Java
    /// class's parameter as `Any` (dotty's `FromJavaObject`). A wildcard argument of a class
    /// stands in the bounds as `app#A`, the parameter `A` of the applied type `app` (dotty's
    /// `skolemizeWildcardArgs`): for `class B[A <: AnyRef, C <: A]`, `B[?, Int]` checks `Int`
    /// against `B[?, Int]#A`. An applied alias of a type lambda, as `IsMappedBy[F]` in
    /// `T: IsMappedBy[F]`, gives the lambda's bounds. None if `tycon` is not a class, alias or abstract type taking
    /// parameters, or not a class and an argument is a wildcard.
    pub fn param_bounds(&mut self, app: TypeId, tycon: TypeId, args: &[TypeId]) -> Option<Vec<TypeId>> {
        let wild = args.iter().any(|&a| self.u.bounds(a).is_some());
        let Some((prefix, s)) = self.tycon_symbol(tycon) else {
            let lambda = self.u.dealias(tycon);
            return instantiated_params(self.u, lambda, args).filter(|_| !wild);
        };
        self.complete(s);
        let seen = |t: &mut Self, info: TypeId| match (prefix, t.u.symbol(s).owner) {
            (Some(p), Some(o)) if t.u.is_class(o) => t.u.as_seen_from(info, p, o),
            _ => info,
        };
        if self.u.symbol(s).kind == Kind::Class {
            let params = self.u.type_params(s);
            if params.len() != args.len() {
                return None;
            }
            let skolemized = skolemized_args(self.u, app, &params, args);
            let infos = params.into_iter().map(|p| {
                self.complete(p);
                let info = self.u.info(p);
                let info = seen(self, info);
                let info = self.u.subst_approx(info, s, &skolemized);
                match self.u.bounds(info) {
                    Some((lo, hi))
                        if self.is_java_member(p)
                            && self.u.class_symbol(hi) == Some(self.u.defn().object) =>
                    {
                        self.u.intern_type(Type::Bounds(lo, tasty::ANY))
                    }
                    _ => info,
                }
            });
            return Some(infos.collect());
        }
        if wild {
            return None;
        }
        let info = self.u.info(s);
        let info = seen(self, info);
        let lambda = match self.u.lambda(info) {
            Some(_) => info,
            None => self.u.type_alias(info).or_else(|| self.u.bounds(info).map(|(_, hi)| hi))?,
        };
        instantiated_params(self.u, lambda, args)
    }

    /// Tells whether an argument `S` of application `app` with a wildcard argument has bounds
    /// that refer to `app`, as `S <: BS[?, S]` for `trait BS[T, S <: BS[T, S]]`, where dotty
    /// checks under the skolemized bound `S <: BS[BS[?, S]#T, S]` as a GADT bound (`narrowBound`
    /// in `boundsViolations`).
    pub fn is_wildcard_f_bound(&mut self, app: TypeId, args: &[TypeId]) -> bool {
        args.iter().any(|&a| {
            let Some((_, s)) = self.u.sym_ref(a) else { return false };
            if !matches!(self.u.symbol(s).kind, Kind::TypeParam | Kind::Type) {
                return false;
            }
            self.complete(s);
            let info = self.u.info(s);
            has_part(self.u, info, app)
        })
    }

    /// Finds the prefix and symbol of type constructor `tycon`, a reference to a type symbol.
    pub fn tycon_symbol(&mut self, tycon: TypeId) -> Option<(Option<TypeId>, SymbolId)> {
        match *self.u.ty(tycon) {
            Type::Sym(p, s) if self.u.is_type_symbol(s) => Some((p, s)),
            Type::TypeRef(p, _) => self.u.resolve_ref(tycon).map(|s| (Some(p), s)),
            _ => None,
        }
    }
}

/// Gives `args` of class application `app` with each wildcard replaced by `app#P`, `P` its
/// parameter in `params` (dotty's `skolemizeWildcardArgs`).
fn skolemized_args(u: &mut Universe, app: TypeId, params: &[SymbolId], args: &[TypeId]) -> Vec<TypeId> {
    (args.iter().zip(params))
        .map(|(&a, &p)| match u.bounds(a) {
            Some(_) => u.intern_type(Type::Sym(Some(app), p)),
            None => a,
        })
        .collect()
}

/// Tells whether `t` has `part` as a part.
fn has_part(u: &mut Universe, t: TypeId, part: TypeId) -> bool {
    let mut found = false;
    u.map_type(t, &mut |_, p| {
        found |= p == part;
        None
    });
    found
}

/// Gives the bounds of the parameters of type lambda `lambda`, instantiated with `args`.
fn instantiated_params(u: &mut Universe, lambda: TypeId, args: &[TypeId]) -> Option<Vec<TypeId>> {
    let (binder, names, params) = u.lambda(lambda).map(|l| (l.binder, l.names(), l.params.to_vec()))?;
    if params.len() != args.len() {
        return None;
    }
    Some(params.into_iter().map(|(_, b)| u.subst(b, binder, &names, args)).collect())
}
