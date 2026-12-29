// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! `apply` inserted on an applied value (dotty's `tryInsertApplyOrImplicit`), an extension
//! method `apply` if the member does not apply (`tryWithImplicitOnQualifier`).

use super::implicits::{Candidate, Goal, QualifierView, Viewed};
use super::{Pt, Refusal, Typer, trial::Trial};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::Type;

/// The refusal of an application of a value without `apply`, as a trial of dotty fails.
pub const NOT_APPLICABLE: Refusal = super::report::NON_METHOD;

impl Typer<'_> {
    /// Tells whether `tree` has a method type, so that `tree.apply(args)` is `tree(args)` (dotty's
    /// `trySimplifyApply`).
    pub fn is_unapplied_method(&mut self, tree: TNodeId) -> bool {
        let tpe = self.tpd.tpe(tree);
        let info = self.method_info(tpe).unwrap_or(tpe);
        matches!(self.u.ty(info), Type::Method { .. })
    }

    /// `f`, or `f.apply` if `f` is not a method, the alternative chosen by `pt`, arguments or
    /// type arguments; a context function value applied to its implicit arguments first unless
    /// the arguments are `using` ones, a method with an implicit clause before type arguments,
    /// a call of a transparent inline method expanded (dotty's `adaptToArgs`).
    pub fn with_apply(&mut self, f: TNodeId, pt: Pt, ctx: Ctx) -> Result<TNodeId, Refusal> {
        let tpe = self.tpd.tpe(f);
        let info = self.method_info(tpe).unwrap_or(tpe);
        if let Some(result) = self.u.poly(info).map(|p| p.result)
            && !matches!(self.u.ty(result), Type::Method { .. } | Type::Poly { .. })
            && matches!(pt, Pt::Fun(_))
        {
            let applied = self.with_type_vars(f)?;
            return self.with_apply(applied, pt, ctx);
        }
        if matches!(pt, Pt::PolyFun(_)) && self.u.method(info).is_some_and(|m| m.implicit) {
            let applied = self.implicit_clause_applied(f, pt, ctx)?;
            return if applied == f { Ok(f) } else { self.with_apply(applied, pt, ctx) };
        }
        if matches!(self.u.ty(info), Type::Method { .. } | Type::Poly { .. } | Type::Error) {
            return Ok(f);
        }
        if let Pt::Fun(p) = pt
            && !self.protos[p].using
            && let Some(applied) = self.context_function_applied(f, Pt::Any, ctx)
        {
            return self.with_apply(applied?, pt, ctx);
        }
        let f = self.inlined_transparent(f, Pt::Any, ctx).unwrap_or(f);
        let f = self.scala2_macro_call(f).unwrap_or(f);
        let tpe = self.widen_if_unstable(self.tpd.tpe(f));
        if let Some(apply) = self.poly_apply(f, tpe, self.tpd.span(f).to_synthetic()) {
            return Ok(apply);
        }
        let Some(found) = self.members_found(tpe, nme::APPLY, false) else {
            if self.instantiates_selected(f) {
                return self.with_apply(f, pt, ctx);
            }
            if let Pt::Fun(_) = pt
                && let Some(apply) = self.structural_apply(f, tpe, ctx)
            {
                return Ok(apply);
            }
            let proxy = match pt {
                Pt::Fun(_) | Pt::PolyFun(_) => self.proxy_companion(f, pt, ctx),
                _ => None,
            };
            if let Some(proxy) = proxy {
                return Ok(proxy);
            }
            if !matches!(pt, Pt::Fun(_) | Pt::PolyFun(_)) {
                return Err(NOT_APPLICABLE);
            }
            if let Some(apply) = self.extension_apply(f, pt, ctx) {
                return Ok(apply);
            }
            return self.dynamic_apply_insertion(f, ctx)?.ok_or(NOT_APPLICABLE);
        };
        if self.extension_visible(nme::APPLY, ctx)
            && let Some(QualifierView::Extension) =
                self.qualifier_view(f, (tpe, &found.syms), nme::APPLY, pt, ctx)
            && let Some(apply) = self.extension_apply(f, pt, ctx)
        {
            return Ok(apply);
        }
        let syms = self.accessible_alternatives(found.syms.clone(), tpe, ctx);
        let sym = match self.choose(&syms, Some(tpe), pt, ctx) {
            Err(_) if self.unusable_for_inference(pt) => return Ok(self.error_tree(self.tpd.span(f))),
            chosen => chosen.map_err(|e| e.what)?,
        };
        if !self.is_accessible_from(sym, Some(tpe), ctx) {
            if let Some(apply) = self.extension_apply(f, pt, ctx) {
                return Ok(apply);
            }
            return self.dynamic_apply_insertion(f, ctx)?.ok_or(NOT_APPLICABLE);
        }
        self.check_reference(sym, Some(tpe), ctx)?;
        let name = syntax::ast::TName { name: self.name(nme::APPLY), is_type: false };
        let prefix = self.with_open_upper(tpe);
        let apply_tpe = self.ref_type(Some(prefix), sym);
        let span = self.tpd.span(f).to_synthetic();
        let select = self.tpd.node(T::Select { qualifier: f, name }, span, Some(apply_tpe), Some(sym));
        self.check_array_select(select, tpe, sym);
        Ok(select)
    }

    /// Gives the tree of call `id` of function `fun`, typed as `f`, that `with_apply` refuses for
    /// `what`: `NoMatchingOverload` where `unmatched_apply` reports it, else `what` unsupported.
    pub fn unapplied(
        &mut self,
        (id, fun): (NodeId, NodeId),
        f: TNodeId,
        what: Refusal,
        pt: Pt,
        ctx: Ctx,
    ) -> TNodeId {
        let reported = match what {
            super::overloads::NO_APPLICABLE => self.unmatched_apply(fun, f, pt, ctx),
            _ => None,
        };
        reported.unwrap_or_else(|| self.unsupported(id, what))
    }

    /// Reports `NoMatchingOverload` for identifier `id`, typed as `f`, a value whose `apply`
    /// alternatives none of `pt`'s arguments match, as `Tag(main, 1, sub)` where `object Tag`
    /// overloads `apply`, and returns an error tree; `None` for a method or context function
    /// value and where dotty may word it otherwise (dotty's `tryInsertApplyOrImplicit`, which
    /// tries no view on a qualifier with an `apply`).
    fn unmatched_apply(&mut self, id: NodeId, f: TNodeId, pt: Pt, ctx: Ctx) -> Option<TNodeId> {
        let tpe = self.tpd.tpe(f);
        let info = self.method_info(tpe).unwrap_or(tpe);
        if !matches!(self.ast.tree(id), Tree::Ident { .. })
            || matches!(self.u.ty(info), Type::Method { .. } | Type::Poly { .. })
            || self.is_context_function_type(tpe)
        {
            return None;
        }
        let tpe = self.widen_if_unstable(tpe);
        let found = self.members_found(tpe, nme::APPLY, false)?;
        let syms = self.accessible_alternatives(found.syms, tpe, ctx);
        let syms = self.without_clashing(syms);
        self.overload_error(id, (&syms, Some(tpe)), (pt, ctx), None)
    }

    /// The span of the tree `f` adapts by applying context functions to implicit arguments, the
    /// span of `f` itself if it is no such adaptation.
    pub fn adapted_span(&self, f: TNodeId) -> Span {
        let context_apply = |t: TNodeId| {
            let owner = self.tpd.sym(t).and_then(|m| self.u.symbol(m).owner);
            owner.is_some_and(|c| self.u.full_name(c).starts_with("scala.ContextFunction"))
        };
        let mut t = f;
        while self.tpd.span(t).is_synthetic() {
            t = match *self.tpd.tree(t) {
                T::Apply { fun, .. } if context_apply(fun) => fun,
                T::Select { qualifier, .. } if context_apply(t) => qualifier,
                _ => return self.tpd.span(f),
            };
        }
        self.tpd.span(t)
    }

    /// Types `f.apply` as a call of the extension method `apply` of implicit value `c`.
    pub fn implicit_apply(&mut self, f: TNodeId, c: Candidate, pt: Pt, ctx: Ctx) -> TNodeId {
        let (id, name) = self.apply_selection(f);
        self.implicit_extension_select(id, f, c, name, pt, ctx)
    }

    /// Makes the untyped selection `f.apply` and its name.
    fn apply_selection(&mut self, f: TNodeId) -> (NodeId, TName) {
        let name = TName { name: self.name(nme::APPLY), is_type: false };
        let span = self.tpd.span(f);
        let qualifier = self.spliced(f);
        let id = self.ast.node(Tree::Select { qualifier, name });
        self.ast.with_span(id, Span::synthetic(span.start(), span.end()));
        (id, name)
    }

    /// `f.apply` as a call of an extension method `apply` in scope that takes `f` or in the
    /// implicit scope of `f`'s type, or of the `apply` of `f` converted by an implicit view, as
    /// `"abc"(1)`, if there is one; an error tree if the view search is refused.
    fn extension_apply(&mut self, f: TNodeId, pt: Pt, ctx: Ctx) -> Option<TNodeId> {
        let (id, name) = self.apply_selection(f);
        let span = self.tpd.span(f);
        if self.extension_visible(nme::APPLY, ctx) && !self.extensions_reject(f, nme::APPLY, pt, ctx) {
            return Some(self.extension_or_view_select(id, f, name, pt, ctx));
        }
        let trial = Trial::start(self);
        match self.viewed(f, Goal::Member(nme::APPLY), ctx) {
            Ok(Some(Viewed::Extension(c))) => Some(self.implicit_extension_select(id, f, c, name, pt, ctx)),
            Ok(Some(Viewed::Converted(converted))) => self.with_apply(converted, pt, ctx).ok(),
            Err(what) => Some(self.unsupported_tree(span, what)),
            Ok(None) if trial.refused(self) => Some(self.error_tree(span)),
            Ok(None) => {
                trial.rollback(self);
                None
            }
        }
    }
}
