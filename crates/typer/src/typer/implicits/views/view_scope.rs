// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Where a view search looks, and the types it does not convert from or to.

use super::super::super::type_ops::TypeOps;
use super::super::super::{Refusal, Typer};
use super::super::scope::ImplicitScope;
use super::{Goal, ViewSearch};
use tasty::{Kind, Type, TypeId};

impl ViewSearch<'_> {
    /// Collects the implicit scope of a view of `from`, widened, to the goal and of the types
    /// `args` of the arguments its member is called with, with the containers
    /// of extension methods in that of `from`, those that are eligible outside the opaque types
    /// around the search; fails when the scope holds an extension method of the selected name itself
    /// (dotty's `ViewProto` of `argument.tpe.widen`).
    pub fn scope(&self, t: &mut Typer<'_>, from: TypeId, args: &[TypeId]) -> Result<ImplicitScope, Refusal> {
        let from = t.u.widen(from);
        let mut scope = ImplicitScope::of(t, from)?;
        let targets = match self.goal {
            Goal::Conform(pt) => vec![pt],
            Goal::Applied(_, proto) => proto.arg_types().to_vec(),
            _ => args.to_vec(),
        };
        for target in targets {
            for c in t.implicit_scope(target)? {
                scope.add_implicit(t.u, c);
            }
        }
        if let Some(name) = self.goal.member()
            && scope.implicits.iter().any(|c| {
                let s = t.u.symbol(c.sym);
                s.name == name && s.is_extension()
            })
        {
            return Err(Refusal::gap("extension method in the implicit scope"));
        }
        let eligibility = self.eligibility(t);
        if t.within_opaques(self.ctx.owner) {
            for group in [&mut scope.implicits, &mut scope.containers] {
                group.retain(|&c| {
                    t.eligible_in_scope(c, None, &mut |t, c| eligibility.candidate_kind(t, c).is_eligible())
                });
            }
        }
        Ok(scope)
    }
}

impl TypeOps<'_> {
    /// Tells whether `pt` is `AnyVal`, or, without a `| Null`, `Any`, `AnyRef`, `Matchable` or
    /// `Unit`, which no conversion targets; not an abstract type bounded by one of them (dotty's
    /// `isRef` after `stripNull`, `AnyVal` in `adaptToSubType`).
    pub fn is_top_like(&mut self, pt: TypeId) -> bool {
        let pt = self.zonk(pt);
        let nullable = self.u.dealias(pt);
        let stripped = self.strip_null(nullable);
        let pt = self.u.dealias(stripped);
        let tycon = self.u.applied(pt).map_or(pt, |(tycon, _)| tycon);
        if matches!(self.u.ty(pt), Type::Flexible(_))
            || self
                .u
                .sym_of(tycon)
                .is_some_and(|s| matches!(self.u.symbol(s).kind, Kind::Type | Kind::TypeParam))
        {
            return false;
        }
        let b = self.u.defn();
        let class = self.u.class_symbol(pt);
        class.is_some_and(|c| {
            c == b.any
                || c == b.object
                || c == b.matchable
                || Some(c) == b.any_val && stripped == nullable
                || self.u.full_name(c) == crate::defn::UNIT
        })
    }

    /// Tells whether `from` is `Null` or `Nothing`, which no conversion takes
    /// (`isUnderSpecifiedArgument`).
    pub fn is_underspecified_arg(&mut self, from: TypeId) -> bool {
        let widened = self.u.widen(from);
        let b = self.u.defn();
        self.u.class_symbol(widened).is_some_and(|c| c == b.nothing || c == b.null)
    }
}
