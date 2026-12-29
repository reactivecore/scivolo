// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Applied aliases and abstract types, whose arguments are substituted into their right-hand
//! side or upper bound.

use crate::tags::OPAQUE;
use crate::types::{NameId, Type, TypeId};
use crate::{ANY, Kind, SymbolId, Universe};

/// How many opaque types `dealias_opaque` follows.
const MAX_STEPS: u32 = 64;

impl Universe {
    /// `tycon[args]` with `tycon` an alias of a type lambda, also by a refinement of its prefix's
    /// type (`f.A[Int]` of `f: R` with `R <: Foo { type A[T] = Long }`): its body as seen from
    /// the prefix of `tycon`, arguments substituted. An opaque type read from TASTy is no alias
    /// until opaque types are elided.
    pub fn expand(&mut self, tycon: TypeId, args: &[TypeId]) -> Option<TypeId> {
        self.applied_info(tycon, args, false)
    }

    /// `expand`, or for `tycon` an abstract type bounded by a type lambda, that lambda's body,
    /// met with the bounds of the abstract types overriding it in the class of its prefix and with
    /// the one a refinement of its prefix's type bounds it by, which may be the only one to declare
    /// it, as `List[Int]` for `x.G[Int]` of `x: { type G[X] <: List[X] }` (dotty's `superType` of
    /// an applied type).
    pub fn expand_upper(&mut self, tycon: TypeId, args: &[TypeId]) -> Option<TypeId> {
        self.applied_info(tycon, args, true)
    }

    fn applied_info(&mut self, tycon: TypeId, args: &[TypeId], upper: bool) -> Option<TypeId> {
        let (prefix, alias) = match *self.ty(tycon) {
            Type::Sym(p, s) => (p, Some(s)),
            Type::TypeRef(p, n) => (Some(p), self.resolve(p, n, true)),
            _ => (None, None),
        };
        let Some(alias) = alias else {
            let Type::TypeRef(p, n) = *self.ty(tycon) else { return None };
            let refined = self.refinement_named(p, n)?;
            return self.lambda_applied(refined, args, upper);
        };
        let kind = self.symbol(alias).kind;
        if kind != Kind::Type && !(upper && kind == Kind::TypeParam) {
            return None;
        }

        let refined = prefix.and_then(|p| self.refinement_info(p, alias));
        if let Some(refined) = refined.and_then(|r| self.type_alias(r)) {
            return self.lambda_applied(refined, args, upper);
        }
        if self.symbol(alias).flags.has(OPAQUE) && self.symbol(alias).tree.is_some() {
            return match (self.is_hidden_opaque(alias), upper) {
                (false, _) => self.expand_opaque(tycon, args),
                (true, true) => {
                    let applied = self.intern_applied(tycon, args);
                    self.opaque_upper(applied)
                }
                (true, false) => None,
            };
        }

        if upper && let Some(given) = prefix.and_then(|p| self.wildcard_arg_applied(p, alias, args)) {
            return Some(given);
        }
        let own = match prefix {
            Some(p) if upper && let Some(met) = self.overriding_bounds(p, alias) => met,
            Some(p) => self.member_info(p, alias),
            None => self.info(alias),
        };
        let own = self.lambda_applied(own, args, upper);
        match (refined.filter(|_| upper).and_then(|r| self.lambda_applied(r, args, upper)), own) {
            (Some(r), Some(o)) => {
                let o = self.bounds(o).map_or(o, |(_, hi)| hi);
                Some(self.glb(r, o))
            }
            (r, o) => o.or(r),
        }
    }

    /// Determines the upper bound of `prefix.p[args]` for a higher-kinded class type parameter `p`
    /// that the type of `prefix` gives an argument with a wildcard in it: that argument and the
    /// bound of `p`, each applied, intersected, as `Def[?, Int]` for `d.U[Int]` of `d: Def[?, Int]`,
    /// `class Def[O, G] extends Dsl[[X] =>> Def[O, X]]` and `trait Dsl[U[_]]` (dotty's `argDenot`).
    pub fn wildcard_arg_applied(&mut self, prefix: TypeId, p: SymbolId, args: &[TypeId]) -> Option<TypeId> {
        let info = self.class_param_info(prefix, p)?;
        let (_, hi) = self.bounds(info)?;
        let parts = match *self.ty(hi) {
            Type::And(a, b) => vec![a, b],
            _ => vec![hi],
        };
        let applied: Option<Vec<TypeId>> =
            parts.into_iter().map(|part| self.lambda_applied(part, args, true)).collect();
        let any = self.defn().any;
        let mut applied = applied?;
        applied.retain(|&t| !self.is_exactly(t, any));
        Some(applied.into_iter().reduce(|a, b| self.intern_type(Type::And(a, b))).unwrap_or(ANY))
    }

    /// Expands `tycon[args]`, `tycon` an opaque type, whatever the scope: the body of its
    /// right-hand side as seen from the prefix of `tycon`, arguments substituted (for erasure).
    pub fn expand_opaque(&mut self, tycon: TypeId, args: &[TypeId]) -> Option<TypeId> {
        let rhs = self.seen_opaque_rhs(tycon)?;
        self.lambda_applied(rhs, args, false)
    }

    /// Dealiases `t` and replaces opaque types by their right-hand sides, as generic signatures
    /// see types after `ElimOpaque`.
    pub fn dealias_opaque(&mut self, t: TypeId) -> TypeId {
        let mut t = self.dealias(t);
        for _ in 0..MAX_STEPS {
            let next = match self.applied(t).map(|(c, a)| (c, a.to_vec())) {
                Some((tycon, args)) => self.expand_opaque(tycon, &args),
                None => self.seen_opaque_rhs(t),
            };
            match next {
                Some(n) => t = self.dealias(n),
                None => break,
            }
        }
        t
    }

    /// Determines the right-hand side of opaque type reference `tycon` as seen from its prefix,
    /// whatever the scope, as `String` for `N.T` with `trait S[A] { opaque type T = A }` and
    /// `object N extends S[String]`; that of the opaque type by which the class of its prefix
    /// overrides abstract type `tycon` (dotty's `TypeRef.translucentSuperType`).
    pub fn seen_opaque_rhs(&mut self, tycon: TypeId) -> Option<TypeId> {
        let s = self.referenced(tycon).filter(|&s| self.symbol(s).kind == Kind::Type)?;
        let prefix = match *self.ty(tycon) {
            Type::Sym(p, _) => p,
            Type::TypeRef(p, _) => Some(p),
            _ => None,
        };
        if !self.symbol(s).is_opaque() {
            let overriding = self.overriding_opaque(prefix?, s)?;
            return self.seen_opaque_rhs(overriding);
        }
        let rhs = self.opaque_rhs(s)?;
        Some(match (prefix, self.symbol(s).owner) {
            (Some(p), Some(o)) if self.symbol(o).kind == Kind::Class => self.as_seen_from(rhs, p, o),
            _ => rhs,
        })
    }

    /// The body of type lambda `info`, an alias of one (an export forwarder read from TASTy), or
    /// with `upper` of its upper bound, arguments `args` substituted; none without `upper` for
    /// higher-kinded bounds `[X] =>> >: L <: H`, which alias nothing; with `upper`, a bound that
    /// is an alias of a type lambda or of a class constructor taking `args`, or such a class,
    /// applied to them, as `List[Int]`
    /// of `u.Y[Int]` for `u: U[List]` and `trait U[X <: AnyKind] { type Y <: X }`.
    fn lambda_applied(&mut self, info: TypeId, args: &[TypeId], upper: bool) -> Option<TypeId> {
        let info = self.type_alias(info).unwrap_or(info);
        let info = self.bounds(info).filter(|_| upper).map_or(info, |(_, hi)| hi);
        let Some((binder, names, result)) = self.lambda(info).map(|l| (l.binder, l.names(), l.result)) else {
            let dealiased = self.dealias(info);
            if upper && dealiased != info {
                return self.lambda_applied(dealiased, args, upper);
            }
            let class = self.sym_of(info).filter(|&c| upper && self.is_class(c))?;
            let arity = self.type_params(class).len();
            return (arity > 0 && arity == args.len()).then(|| self.intern_applied(info, args));
        };
        if !upper && matches!(self.ty(result), Type::Bounds(..)) {
            return None;
        }
        Some(self.subst(result, binder, &names, args))
    }

    /// Replaces in `t` the parameters of lambda `binder`, named `names`, by `args`, but not inside
    /// a binding type of `binder` nested in `t`, whose parameters they are; a union whose parts
    /// become the same type becomes that type (dotty's `OrType.make`).
    pub fn subst(&mut self, t: TypeId, binder: crate::Binder, names: &[NameId], args: &[TypeId]) -> TypeId {
        self.map_type_and_kept_sets(t, &mut |u, x| match *u.ty(x) {
            Type::Local(b, n) if b.0 == binder.0 => {
                names.iter().position(|&m| m == n).and_then(|i| args.get(i).copied())
            }
            Type::Param(b, i) if b == binder => args.get(i as usize).copied(),
            Type::Lambda { binder: b, .. }
            | Type::Poly { binder: b, .. }
            | Type::Method { binder: b, .. }
                if b == binder && x != t =>
            {
                Some(x)
            }
            Type::Or(a, b, soft) => {
                let (x, y) = (u.subst(a, binder, names, args), u.subst(b, binder, names, args));
                Some(if (x, y) != (a, b) && x == y { x } else { u.intern_type(Type::Or(x, y, soft)) })
            }
            _ => None,
        })
    }
}
