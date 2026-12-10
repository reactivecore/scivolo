// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Trees whose type conforms neither to the expected type nor converts to it (dotty's
//! `TypeMismatch`), reported where dotty adapts no further, with the note of a `null` no view was
//! searched for or of a match type that does not reduce.

use super::Typer;
use super::constants::{is_numeric, of_type};
use super::mismatch_args::Arg;
use super::patterns::MAX_ALIAS_STEPS;
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::Span;
use tasty::{Kind, Type, TypeId};

impl Typer<'_> {
    /// `TypeMismatch` for `tree` in `ctx`, whose type does not conform to `pt`, an error tree;
    /// `None` where dotty may adapt it otherwise, report it elsewhere or word the message otherwise,
    /// unless in the code of `typeChecks`, whose messages are dropped.
    pub fn type_mismatch(&mut self, tree: TNodeId, pt: TypeId, ctx: Ctx) -> Option<TNodeId> {
        let span = self.written_span(tree);
        let found = self.tpd.tpe(tree);
        let pt = self.reported_pt(found, pt)?;
        if span.is_synthetic()
            || !span.exists()
            || !self.is_plain_tree(tree)
                && !self.is_written_closure(tree)
                && !self.is_unconstrained_expansion(tree, pt)
        {
            return None;
        }
        let widened = self.u.widen(found);
        let note = self.match_reduction_note(found, pt)?;
        let stuck_pt = self.u.stuck_case(pt).is_some();
        let null_found = self.u.class_symbol(widened) == Some(self.u.defn().null);
        if null_found && !note.is_empty() || !null_found && self.unspecific(widened, pt, stuck_pt) {
            return None;
        }
        let text = self.mismatch_text(found, widened, pt, stuck_pt);
        let viewable = !null_found && !stuck_pt;
        if text.is_none() && self.checked_code.is_none()
            || viewable && self.inherits_twice(widened, pt)
            || viewable && self.constant_converts(tree, found, pt)
            || !null_found && self.view_may_apply(widened, pt, ctx)
            || !self.certain_mismatch_context(span, ctx, Arg::Mismatch(Some(widened)))
        {
            return None;
        }
        let (found_text, required) = text.unwrap_or_else(|| (self.u.show_user(found), self.u.show_user(pt)));
        let mut msg = super::errors::type_mismatch(&found_text, &required);
        if null_found {
            msg.text += &super::errors::too_unspecific_note(&required);
        }
        msg.text += &note;
        self.diags.error_at(span.start(), span.end(), span.point(), msg);
        if self.checked_code.is_some() && !null_found && self.view_suggested(widened, pt, ctx) {
            self.unlisted_messages();
        }
        Some(self.error_tree(span))
    }

    /// Tells whether dotty may still type `tree`, which neither conforms to `pt` nor converts to
    /// it, with `pt`: it conforms to `pt` with the open type variables of `pt` approximated by
    /// wildcards, the typer decides the conformance with less than dotty
    /// (`mismatch_beyond_typer`, `mismatch_doubtful`), a numeric constant converts, or a base
    /// class inherits a class of `pt` twice.
    pub fn mismatch_uncertain(&mut self, tree: TNodeId, pt: TypeId) -> bool {
        let found = self.tpd.tpe(tree);
        if self.mismatch_beyond_typer(found, pt) {
            return true;
        }
        let parts = self.type_parts(pt);
        if parts.into_iter().any(|p| matches!(self.u.ty(p), Type::Var(_))) {
            let approximated = self.types().wild_approx(pt);
            if self.types().frozen_conforms(found, approximated) {
                return true;
            }
        }
        if self.mismatch_doubtful(found, pt) {
            return true;
        }
        let widened = self.u.widen(found);
        let null_found = self.u.class_symbol(widened) == Some(self.u.defn().null);
        let viewable = !null_found && self.u.stuck_case(pt).is_none();
        viewable && (self.inherits_twice(widened, pt) || self.constant_converts(tree, found, pt))
    }

    /// Determines the found and required types as dotty's message shows them, or as `show_user`
    /// shows them where dotty's printer may show them otherwise; a type parameter of a method in
    /// `pt` by its name if `method_params`. `None` where dotty's message would tell two types of
    /// one name apart, or a type shows as no Scala type.
    pub fn mismatch_text(
        &mut self,
        found: TypeId,
        widened: TypeId,
        pt: TypeId,
        method_params: bool,
    ) -> Option<(String, String)> {
        if !self.distinct_names(&[found, widened, pt])
            || self.mentions_bounded_param(&[found, widened, pt])
            || !self.singletons_shown_as_dotty(&[found, widened, pt])
            || widened != found && !self.singleton_shown_as_dotty(widened)
        {
            return None;
        }
        let found_text = self.found_text(found).unwrap_or_else(|| self.shown_found(found, widened));
        let required = match self.plain_text_with(pt, method_params).or_else(|| self.found_text(pt)) {
            Some(text) => text,
            None => {
                let widened_pt = self.u.widen(pt);
                self.shown_found(pt, widened_pt)
            }
        };
        let unshown = |s: &str| s.contains("<notype") || s.contains("<error") || s.contains("<none");
        (!unshown(&found_text) && !unshown(&required)).then_some((found_text, required))
    }

    /// The span of `tree`, as written for the constructor call `new C` stands for and, pointing
    /// at its start, for the block of a closure.
    fn written_span(&self, tree: TNodeId) -> Span {
        let span = self.tpd.span(tree);
        if let T::Block { expr, .. } = *self.tpd.tree(tree)
            && matches!(self.tpd.tree(expr), T::Closure { .. })
        {
            let closure = self.tpd.span(expr);
            return Span::new(closure.start(), closure.end(), closure.start());
        }
        let T::Apply { fun, args } = *self.tpd.tree(tree) else { return span };
        match *self.tpd.tree(fun) {
            T::Select { qualifier, .. }
                if span.is_synthetic()
                    && self.tpd.items(args).is_empty()
                    && matches!(self.tpd.tree(qualifier), T::New { .. }) =>
            {
                Span::new(span.start(), span.end(), span.start())
            }
            _ => span,
        }
    }

    /// `pt` as dotty's message shows it for `found`, which has no open type variables: `pt`, or
    /// with its open variables replaced by their upper bounds where `found` conforms to that
    /// neither, so that dotty's comparison with `pt` surely fails (its `TypeMismatch.reported`).
    fn reported_pt(&mut self, found: TypeId, pt: TypeId) -> Option<TypeId> {
        if self.has_vars(found) {
            return None;
        }
        if !self.has_vars(pt) {
            return Some(pt);
        }
        let upper = self.vars_by_upper_bounds(pt);
        (!self.has_vars(upper) && !self.types().frozen_conforms(found, upper)).then_some(upper)
    }

    fn has_vars(&mut self, t: TypeId) -> bool {
        let parts = self.type_parts(t);
        parts.into_iter().any(|p| matches!(self.u.ty(p), Type::Var(_) | Type::Wildcard(_) | Type::Error))
    }

    /// Whether `found` is a numeric constant dotty converts to the primitive class of `pt` (dotty's
    /// `Constant.convertTo`), which it does not to a singleton, an intersection or a type
    /// `bounded_by_nothing`; or `tree`, of a type other than a constant and not an ascription,
    /// denotes a constant.
    fn constant_converts(&mut self, tree: TNodeId, found: TypeId, pt: TypeId) -> bool {
        let c = match *self.u.ty(found) {
            Type::Constant(tag, bits) => of_type(tag, bits),
            Type::Str(_) => None,
            _ if matches!(self.tpd.tree(tree), T::Typed { .. }) => None,
            _ => self.constant_of(tree),
        };
        let Some(c) = c.filter(is_numeric) else { return false };
        if self.u.is_singleton(pt) {
            return false;
        }
        if self.class_bound(pt).is_none() {
            let dealiased = self.u.dealias(pt);
            return !matches!(self.u.ty(dealiased), Type::And(..)) && !self.bounded_by_nothing(pt);
        }
        self.convert_constant(&c, pt).is_some()
    }

    /// Whether `pt` is `Nothing` or an abstract type whose lower bounds lead to `Nothing` (dotty's
    /// `classBound` in `Constant.convertTo`).
    fn bounded_by_nothing(&mut self, pt: TypeId) -> bool {
        let mut t = pt;
        for _ in 0..MAX_ALIAS_STEPS {
            let dealiased = self.u.dealias(t);
            let s = match *self.u.ty(dealiased) {
                Type::Sym(_, s) => s,
                Type::TypeRef(p, n) => {
                    let Some(s) = self.u.resolve(p, n, true) else { return false };
                    s
                }
                _ => return false,
            };
            if !matches!(self.u.symbol(s).kind, Kind::TypeParam | Kind::Type) {
                return s == self.u.defn().nothing;
            }
            let info = self.u.info(s);
            let Type::Bounds(lo, _) = *self.u.ty(info) else { return false };
            t = lo;
        }
        false
    }
}
