// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The types proxies stand for (dotty's `superType`), as `TypeRepr.classSymbol` follows them.

use super::Reflect;
use crate::typer::Refusal;
use tasty::tags::OPAQUE;
use tasty::{Binder, Kind, NO_TYPE, ParamList, SymbolId, Type, TypeId};

/// The refusal of a type the frontend does not know what it stands for.
const UNRESOLVED: Refusal = Refusal::gap("the class of an unresolved type");

/// The class of a match type's case.
pub const MATCH_CASE: &str = "scala.runtime.MatchCase";

/// What the class of a type is found by.
pub enum Shape {
    /// The type is an instance of the class.
    Class(SymbolId),
    /// The type a proxy stands for (dotty's `superType`).
    Under(TypeId),
    /// An intersection.
    And(TypeId, TypeId),
    /// A union.
    Or(TypeId, TypeId),
    /// A type of no class, as a method type.
    None,
}

/// The type lambdas around a type, outermost first.
pub type Lambdas = Vec<(Binder, ParamList)>;

impl Reflect<'_> {
    /// Follows from `t` the types its proxies but refinements stand for, to a class reference
    /// without its arguments, a refinement, an intersection, a union or a type of no class.
    pub fn without_proxies(&mut self, mut t: TypeId) -> TypeId {
        let mut lambdas = Vec::new();
        for _ in 0..tasty::MAX_STEPS {
            if matches!(self.u.ty(t), Type::Refined(..)) {
                return t;
            }
            t = match self.class_shape(t, &mut lambdas) {
                Ok(Shape::Under(u)) => u,
                Ok(Shape::Class(_)) => return self.u.applied(t).map_or(t, |(tycon, _)| tycon),
                _ => return t,
            };
        }
        t
    }

    /// Determines what the class of `t`, inside `lambdas`, is found by; adds `t` to them if it is
    /// a type lambda.
    pub fn class_shape(&mut self, t: TypeId, lambdas: &mut Lambdas) -> Result<Shape, Refusal> {
        if let Some(bounds) = self.lambda_param_bounds(t, lambdas) {
            return Ok(Shape::Under(bounds));
        }
        Ok(match *self.u.ty(t) {
            Type::And(l, r) => Shape::And(l, r),
            Type::Or(l, r, _) => Shape::Or(l, r),
            Type::Lambda { binder, params, result } => {
                lambdas.push((binder, params));
                Shape::Under(result)
            }
            Type::Annotated(u, _)
            | Type::Refined(u, ..)
            | Type::Rec(_, u)
            | Type::ByName(u)
            | Type::Flexible(u)
            | Type::Alias(u)
            | Type::Bounds(_, u)
            | Type::Wildcard(Some(u)) => Shape::Under(u),
            Type::MatchCase(..) => Shape::Under(self.u.class_ref(MATCH_CASE)),
            Type::Match { bound, .. } => Shape::Under(self.u.try_normalize(t).unwrap_or(bound)),
            Type::Method { .. } | Type::Poly { .. } | Type::NoPrefix | NO_TYPE | Type::Wildcard(None) => {
                Shape::None
            }
            Type::Applied(tycon, _)
                if matches!(self.u.ty(tycon), Type::Method { .. } | Type::Poly { .. }) =>
            {
                Shape::Class(self.u.defn().any)
            }
            Type::Applied(tycon, _) => match self.lambda_param_bounds(tycon, lambdas) {
                Some(bounds) => {
                    let upper = self.u.bounds(bounds).map_or(bounds, |(_, hi)| hi);
                    Shape::Under(self.applied_as(t, upper))
                }
                None => self.reference_shape(t, tycon)?,
            },
            Type::Sym(..) | Type::TypeRef(..) => self.reference_shape(t, t)?,
            _ => match self.package_named(t) {
                Some(package) => Shape::Class(package),
                None => Shape::Under(self.u.widen_once(t).ok_or(UNRESOLVED)?),
            },
        })
    }

    /// Finds the package path `t` names, such as `p.q` in the prefix of `p.q.C`, which stands for
    /// the package's class too.
    pub fn package_named(&mut self, t: TypeId) -> Option<SymbolId> {
        let named = match *self.u.ty(t) {
            Type::Package(s) => Some(s),
            Type::TermRef(..) => self.u.resolve_ref(t),
            _ => None,
        };
        named.filter(|&s| self.u.symbol(s).kind == Kind::Package)
    }

    /// The shape of `t`, a reference `tycon` or its application to arguments: its class, else what
    /// its alias, its opaque type or its upper bound stands for.
    fn reference_shape(&mut self, t: TypeId, tycon: TypeId) -> Result<Shape, Refusal> {
        let named = match *self.u.ty(tycon) {
            Type::Sym(prefix, s) => Some((prefix, s)),
            Type::TypeRef(prefix, _) => self.u.resolve_ref(tycon).map(|s| (Some(prefix), s)),
            _ => None,
        };
        if let Some((_, s)) = named {
            let kind = self.u.symbol(s).kind;
            if kind == Kind::Class {
                return Ok(Shape::Class(s));
            }
            if kind.is_term() {
                return Ok(Shape::Under(self.u.widen_once(t).ok_or(UNRESOLVED)?));
            }
        }
        let dealiased = self.u.dealias_step(t);
        if dealiased != t {
            return Ok(Shape::Under(dealiased));
        }
        let opaque = named.filter(|&(_, s)| self.u.symbol(s).flags.has(OPAQUE));
        let under = match opaque {
            Some((prefix, s)) => self.opaque_super_type(t, prefix, s),
            None => self.u.upper_step(t),
        };
        under.filter(|&u| u != t).map(Shape::Under).ok_or(UNRESOLVED)
    }

    /// The type `t`, a reference to opaque type `s` through `prefix` or its application, stands
    /// for: its right-hand side through the `this` of its owner, else its upper bound.
    fn opaque_super_type(&mut self, t: TypeId, prefix: Option<TypeId>, s: SymbolId) -> Option<TypeId> {
        let this = prefix.and_then(|p| self.u.this_of(p)).and_then(|c| self.u.class_symbol(c));
        let unapplied = if this.is_some() && this == self.u.symbol(s).owner {
            self.u.opaque_rhs(s)?
        } else if let Some(hi) = self.u.opaque_upper(t) {
            return Some(hi);
        } else {
            self.u.opaque_underlying(s, prefix)?
        };
        Some(self.applied_as(t, unapplied))
    }

    /// Applies `tycon` to the type arguments of `t`; `tycon` itself if `t` has none or `tycon`
    /// takes none, as `Any` above `F[_]` (dotty's `applyIfParameterized`).
    fn applied_as(&mut self, t: TypeId, tycon: TypeId) -> TypeId {
        let args = self.type_args(t);
        if args.is_empty() || matches!(self.u.sym_of(tycon), Some(s) if s == self.u.defn().any) {
            return tycon;
        }
        let applied = self.u.intern_applied(tycon, &args);
        self.u.beta_reduced(applied)
    }
}
