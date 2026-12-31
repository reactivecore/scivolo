// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Comparisons with `Any.==` and `Any.!=` (dotty's `checkCanEqual`): operands of which one
//! conforms to the other, else a `CanEqual` instance found or synthesized.

use super::{Refusal, Typer};
use crate::ctx::{Ctx, Mode};
use crate::defn::CAN_EQUAL;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::Span;
use syntax::config::Features;
use tasty::TypeId;
use tasty::tags::{ENUM, OBJECT};

impl Typer<'_> {
    /// Checks comparison `fun(arg)` at `at` of type `arg_tpe` in `ctx`, if `fun` selects `Any.==`
    /// or `Any.!=` of a qualifier (not `!=(x)` of `this`); an error reported there if no
    /// `CanEqual` instance exists.
    pub fn check_can_equal(
        &mut self,
        fun: TNodeId,
        arg_tpe: TypeId,
        at: Span,
        ctx: Ctx,
    ) -> Result<(), Refusal> {
        let Some(sym) = self.tpd.sym(fun) else { return Ok(()) };
        let s = self.u.symbol(sym);
        if s.owner != Some(self.u.defn().any) || !matches!(s.name.as_str(), nme::EQ | nme::NE) {
            return Ok(());
        }
        let T::Select { qualifier, .. } = *self.tpd.tree(fun) else { return Ok(()) };
        let view = self.tpd.sym(self.tpd.meth_part(qualifier)).is_some_and(|s| {
            let flags = self.u.symbol(s).flags;
            flags.has(tasty::tags::IMPLICIT) || flags.has(tasty::tags::GIVEN)
        });
        if matches!(*self.tpd.tree(qualifier), T::Apply { args, .. } if !self.tpd.items(args).is_empty())
            && self.tpd.span(qualifier).is_synthetic()
            && view
        {
            return Err(Refusal::gap("comparison of a converted value"));
        }
        let a = self.tpd.tpe(qualifier);
        self.check_comparable((a, arg_tpe), at, fun, ctx)
    }

    /// Checks that a value of type `pt` can be compared with literal or stable identifier
    /// pattern `pat` in `ctx` (dotty's `checkEqualityEvidence`).
    pub fn check_pattern_equality(&mut self, pat: TNodeId, pt: TypeId, ctx: Ctx) -> Result<(), Refusal> {
        let wildcard =
            matches!(*self.tpd.tree(pat), T::Ident { name } if self.text(name.name) == nme::WILDCARD);
        if !matches!(self.tpd.tree(pat), T::Ident { .. } | T::Select { .. } | T::Literal { .. }) || wildcard {
            return Ok(());
        }
        let path = matches!(self.tpd.tree(pat), T::Ident { .. } | T::Select { .. });
        let package = self.tpd.sym(pat).is_some_and(|s| self.u.symbol(s).kind == tasty::Kind::Package);
        if path && (package || !self.is_stable_path(pat)) {
            return Err(Refusal::gap("pattern that is not a stable identifier"));
        }
        let tpe = self.tpd.tpe(pat);
        if self.u.is_subtype(pt, tpe) {
            return Ok(());
        }
        self.narrow_by_type_pattern(tpe, pt, ctx);
        if self.is_relaxed_pattern(pat, ctx) {
            let widened = self.u.widen(tpe);
            return match self.conforms(widened, pt) {
                true => Ok(()),
                false => Err(Refusal::gap("relaxed equality check of a pattern of another type")),
            };
        }
        let span = self.tpd.span(pat);
        let at = Span::new(span.start(), span.end(), span.start());
        self.check_comparable((tpe, pt), at, pat, ctx)
    }

    /// Tells whether pattern `pat` is an object or enum value that strict equality compares
    /// without a `CanEqual` under `experimental.strictEqualityPatternMatching`.
    fn is_relaxed_pattern(&mut self, pat: TNodeId, ctx: Ctx) -> bool {
        const FEATURE: Features = Features::STRICT_EQUALITY_PATTERN_MATCHING;
        let flags = self.tpd.sym(pat).map(|s| self.u.symbol(s).flags).unwrap_or_default();
        (flags.has(OBJECT) || flags.has(ENUM))
            && self.is_strict_equality(ctx)
            && self.feature_enabled(FEATURE, nme::STRICT_EQUALITY_PATTERN_MATCHING, ctx)
    }

    /// Checks that values of types `a` and `b` can be compared at `at` in `ctx`: one conforms to
    /// the other lifted, else a `CanEqual[a, b]` instance exists, recorded as the evidence of tree
    /// `host`; if none does, E172 is reported there, unless a type is of an error reported before.
    /// Code typed after the typer, by a `typeChecks` in an inline method, is not checked. `Err` if
    /// the search met a candidate outside the subset.
    fn check_comparable(
        &mut self,
        (a, b): (TypeId, TypeId),
        at: Span,
        host: TNodeId,
        ctx: Ctx,
    ) -> Result<(), Refusal> {
        if ctx.after_typer {
            return Ok(());
        }
        let ctx = ctx.with_mode(Mode::EXISTENCE);
        let (a, b) = (self.zonk(a), self.zonk(b));
        let (a, b) = (self.u.widen(a), self.u.widen(b));
        if !self.is_strict_equality(ctx) && self.assumed_can_equal(a, b) {
            return Ok(());
        }

        let (a, b) = (self.fully_defined(a)?, self.fully_defined(b)?);
        let pt = self.can_equal_type(a, b).ok_or(Refusal::gap("CanEqual"))?;
        match self.implicit_arg(pt, at, ctx, 0) {
            Ok(evidence) => {
                self.tpd.set_evidence(host, evidence);
                Ok(())
            }
            Err(r) if !r.is_misfit() => Err(r),
            Err(_) if self.is_of_reported_error(a) || self.is_of_reported_error(b) => Ok(()),
            Err(_) => {
                let l = self.class_or_plain_text(a).unwrap_or_else(|| self.u.show_user(a));
                let r = self.class_or_plain_text(b).unwrap_or_else(|| self.u.show_user(b));
                self.error_at(at, super::errors::cannot_compare(&l, &r));
                Ok(())
            }
        }
    }

    /// Whether one of `a` and `b` conforms to the other lifted, constraining the type variables
    /// in them (dotty's `assumedCanEqual`).
    pub fn assumed_can_equal(&mut self, a: TypeId, b: TypeId) -> bool {
        let (lifted_a, lifted_b) = (self.lifted(a), self.lifted(b));
        self.conforms(a, lifted_b) || self.conforms(b, lifted_a)
    }

    /// Builds the type `CanEqual[l, r]`; `None` if the class path has no `scala.CanEqual`.
    pub fn can_equal_type(&mut self, l: TypeId, r: TypeId) -> Option<TypeId> {
        let class = self.resolve_full_name(CAN_EQUAL, true)?;
        Some(crate::defn::applied(self.u, class, vec![l, r]))
    }

    /// Determines whether `==` in `ctx` needs a `CanEqual` instance: under
    /// `import scala.language.strictEquality` or its compiler flag, and while checking whether a
    /// type has a `CanEqual` with itself.
    pub fn is_strict_equality(&mut self, ctx: Ctx) -> bool {
        ctx.mode.is(Mode::STRICT_EQUALITY)
            || self.feature_enabled(Features::STRICT_EQUALITY, nme::STRICT_EQUALITY, ctx)
    }
}
