//! The typer as the host of inline expansions: it lends them its trees and tables, records the
//! context of each inline call and searches implicit arguments for them.

use super::deferred_errors::NotedText;
use super::implicits::{OTHER_ELEMENTS, UNLISTED, summoned_expansion_failure_text, summoned_not_found_text};
use super::{Refusal, RefusalKind, SearchSite, Typer, errors};
use crate::ctx::{Ctx, Level, Mode};
use crate::inlining::{
    AnnotationCall, Annotations, CheckedErrors, CodeError, ErrorKind, Expanded, Host, ImportSelector,
    Inlining, Lent, MacroCall, MacroError, MacroRefusal, Macros,
};
use crate::pickle::post_typer_annotations;
use crate::tpd::{TNodeId, Tree as T};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use syntax::ast::Span;
use syntax::diag::{Pass, ReportedAt};
use tasty::tags::{INLINE, MACRO};
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

impl Typer<'_> {
    /// `f` run on an inlining of this typer's trees and tables, the typer its host; with
    /// `transparent_only`, only transparent calls expand.
    pub fn with_inlining<R>(&mut self, transparent_only: bool, f: impl FnOnce(&mut Inlining) -> R) -> R {
        let mut u = std::mem::replace(&mut *self.u, Universe::empty());
        let mut tpd = std::mem::take(&mut self.tpd);
        let mut names = std::mem::take(&mut *self.names);
        let mut fresh = std::mem::take(&mut *self.fresh);
        let parts = ((&mut u, &mut tpd), (&mut names, &mut fresh));
        let result = catch_unwind(AssertUnwindSafe(|| {
            f(&mut Inlining::new(parts.0, parts.1, &mut *self, transparent_only))
        }));
        (*self.u, self.tpd, *self.names, *self.fresh) = (u, tpd, names, fresh);
        result.unwrap_or_else(|panic| resume_unwind(panic))
    }

    /// Records `ctx` as the context of `tree` if it is a call of an inline method with all its
    /// arguments, outside an inline method; of a block's result only if it has no context yet.
    pub fn record_inline_call(&mut self, tree: TNodeId, ctx: Ctx) {
        if let T::Block { expr, .. } = *self.tpd.tree(tree) {
            if self.inline_ctxs.contains_key(&expr) {
                return;
            }
            return self.record_inline_call(expr, ctx);
        }
        let Some(meth) = self.tpd.sym(self.tpd.meth_part(tree)) else { return };
        let s = self.u.symbol(meth);
        if s.kind != Kind::Def || !s.flags.has(INLINE) || s.flags.has(MACRO) && self.macros.is_none() {
            return;
        }
        let Some(tpe) = self.tpd.get(tree).tpe else { return };
        let widened = self.u.widen(tpe);
        if !matches!(self.u.ty(widened), Type::Method { .. } | Type::Poly { .. })
            && self.enclosing_inline(ctx.owner).is_none()
        {
            self.inline_ctxs.insert(tree, ctx);
        }
    }

    /// Records `ctx`, out of pattern mode, as the context of extractor `fun` if it is an inline
    /// method outside an inline method.
    pub fn record_inline_extractor(&mut self, fun: TNodeId, ctx: Ctx) {
        let Some(meth) = self.tpd.sym(self.tpd.meth_part(fun)) else { return };
        if self.u.symbol(meth).flags.has(INLINE) && self.enclosing_inline(ctx.owner).is_none() {
            self.inline_ctxs.insert(fun, ctx.with_mode(ctx.mode.without(Mode::PATTERN)));
        }
    }

    fn swap_lent(&mut self, (u, tpd, names, fresh): Lent<'_>) {
        std::mem::swap(&mut *self.u, u);
        std::mem::swap(&mut self.tpd, tpd);
        std::mem::swap(&mut *self.names, names);
        std::mem::swap(&mut *self.fresh, fresh);
    }

    /// Runs `f` on this typer with the trees and tables of `lent`, given back afterwards.
    fn on_lent<R>(&mut self, (u, tpd, names, fresh): Lent<'_>, f: impl FnOnce(&mut Self) -> R) -> R {
        self.swap_lent((&mut *u, &mut *tpd, &mut *names, &mut *fresh));
        let result = catch_unwind(AssertUnwindSafe(|| f(&mut *self)));
        self.swap_lent((u, tpd, names, fresh));
        result.unwrap_or_else(|panic| resume_unwind(panic))
    }
}

impl Host for Typer<'_> {
    fn max_inlines(&self) -> u32 {
        self.max_inlines
    }

    fn check_macros(&self, at: Span) -> bool {
        self.files.cfgs.get(Typer::file_of(self, at)).is_some_and(|c| c.check_macros)
    }

    fn completing(&self) -> Vec<SymbolId> {
        let term = |t| {
            matches!(self.ast.tree(t), syntax::ast::Tree::ValDef { .. } | syntax::ast::Tree::DefDef { .. })
        };
        let completing = self.syms.completions.iter().filter_map(|(&s, c)| match *c {
            crate::symbols::Completion::Completing(t) if term(t) => Some(s),
            _ => None,
        });
        completing.collect()
    }

    fn call_ctx(&self, call: TNodeId) -> Option<Ctx> {
        self.inline_ctxs.get(&call).copied()
    }

    fn within(&mut self, ctx: Ctx, level: Level) -> Ctx {
        Ctx { level: self.levels.push(Some(ctx.level), level), ..ctx }
    }

    fn within_import(&mut self, ctx: Ctx, path: (TypeId, TNodeId), selectors: Vec<ImportSelector>) -> Ctx {
        self.typed_import_ctx(ctx, path, selectors)
    }

    fn copied_call(&mut self, original: TNodeId, copy: TNodeId) {
        if let Some(&ctx) = self.inline_ctxs.get(&original) {
            self.inline_ctxs.insert(copy, ctx);
        }
        if let Some(&ctx) = self.spread_ctxs.get(&original) {
            self.spread_ctxs.insert(copy, ctx);
        }
        if self.quote_bodies.contains(&original) {
            self.quote_bodies.push(copy);
        }
    }

    fn summon(
        &mut self,
        lent: Lent<'_>,
        (pt, ignored): (TypeId, &[SymbolId]),
        at: Span,
        (ctx, force): (Ctx, bool),
    ) -> Result<Option<TNodeId>, Refusal> {
        let (u, tpd, names, fresh) = lent;
        self.swap_lent((&mut *u, &mut *tpd, &mut *names, &mut *fresh));
        let first_var = self.constraint.count();
        let found =
            catch_unwind(AssertUnwindSafe(|| match self.implicit_arg_ignoring((pt, ignored), at, ctx) {
                Ok(t) if !force => self.define_tree_since(t, first_var).map(|()| Some(t)),
                Ok(t) => self.define_tree(t, true).map(|()| Some(t)),
                Err(r) if r.is_misfit() && r != OTHER_ELEMENTS => Ok(None),
                Err(r) => Err(r),
            }));
        self.swap_lent((u, tpd, names, fresh));
        found.unwrap_or_else(|panic| resume_unwind(panic))
    }

    fn missing_summoned(
        &mut self,
        lent: Lent<'_>,
        pt: TypeId,
        (at, inner): (Span, Span),
        site: SearchSite,
    ) -> bool {
        let (u, tpd, names, fresh) = lent;
        self.swap_lent((&mut *u, &mut *tpd, &mut *names, &mut *fresh));
        let reported = catch_unwind(AssertUnwindSafe(|| {
            let failed = summoned_expansion_failure_text(self, pt, site);
            let unsupplied = failed.is_some() || self.summon_unsupplied(pt, site);
            let fails = !unsupplied && self.summon_fails(pt, inner, site);
            let listed = unsupplied || fails && self.found_note_unknown(pt, site);
            if !listed && !(site.checked && fails) {
                return false;
            }
            let text = failed.or_else(|| summoned_not_found_text(self, pt));
            let text = text.or_else(|| (!listed).then(|| UNLISTED.to_owned()));
            let Some(text) = text else { return false };
            if listed {
                let at = if inner.exists() { inner } else { at };
                self.late.expansions.push(NotedText { at, text: text.clone() });
            }
            self.inlined_error_at(at, inner, errors::missing_implicit(text));
            true
        }));
        self.swap_lent((u, tpd, names, fresh));
        reported.unwrap_or_else(|panic| resume_unwind(panic))
    }

    fn this_call_hides_implicits(&mut self, lent: Lent<'_>, ctx: Ctx) -> Result<bool, Refusal> {
        self.on_lent(lent, |t| Typer::this_call_hides_implicits(t, ctx))
    }

    fn check_access(
        &mut self,
        lent: Lent<'_>,
        (sym, prefix): (SymbolId, TypeId),
        ctx: Ctx,
        spans: (Span, Span),
    ) -> Result<(), Refusal> {
        self.on_lent(lent, |t| t.check_inlined_access(sym, prefix, ctx, spans))
    }

    fn error(&mut self, at: Span, msg: String) {
        self.late.expansions.push(NotedText { at, text: msg.clone() });
        self.error_at(at, msg);
    }

    fn conformed_arg(&mut self, lent: Lent<'_>, arg: TNodeId, required: TypeId) -> Option<TNodeId> {
        let (u, tpd, names, fresh) = lent;
        let at = tpd.span(arg);
        self.swap_lent((&mut *u, &mut *tpd, &mut *names, &mut *fresh));
        let conformed = catch_unwind(AssertUnwindSafe(|| {
            if let Some(converted) = self.converted_constant(arg, required) {
                return Ok(converted);
            }
            let found = self.tpd.tpe(arg);
            let widened = self.u.widen(found);
            let text = self.mismatch_text(found, widened, required, false, &[]);
            let (found, required) =
                text.unwrap_or_else(|| (self.u.show_user(found), self.u.show_user(required)));
            Err(errors::type_mismatch(&found, &required))
        }));
        self.swap_lent((u, tpd, names, fresh));
        match conformed.unwrap_or_else(|panic| resume_unwind(panic)) {
            Ok(converted) => Some(converted),
            Err(msg) => {
                self.late.expansions.push(NotedText { at, text: msg.text.clone() });
                self.error_at(at, msg);
                None
            }
        }
    }

    fn with_poly_args(&mut self, lent: Lent<'_>, apply: TNodeId, params: &[TypeId]) -> Result<(), Refusal> {
        self.on_lent(lent, |t| t.with_macro_poly_args(apply, params))
    }

    fn macro_vararg(
        &mut self,
        lent: Lent<'_>,
        arg: TNodeId,
        param: TypeId,
        meth: Option<SymbolId>,
    ) -> TNodeId {
        self.on_lent(lent, |t| t.macro_vararg(arg, param, meth))
    }

    fn inlined_error(&mut self, at: Span, inner: Span, msg: String) {
        let noted = if inner.exists() { inner } else { at };
        self.late.expansions.push(NotedText { at: noted, text: msg.clone() });
        self.inlined_error_at(at, inner, msg);
    }

    fn warning(&mut self, at: Span, msg: String, call: Span) {
        let from = self.diags.items.len();
        self.warning_at(at, msg);
        let file = Typer::file_of(self, call);
        self.diags.mark_reported(from, ReportedAt { pass: Pass::Inlining, file });
    }

    fn has_errors(&self) -> bool {
        self.diags.has_errors()
    }

    fn file_of(&self, at: Span) -> usize {
        Typer::file_of(self, at)
    }

    fn source_line(&self, at: Span) -> Option<(String, usize)> {
        if !at.exists() || at.is_in_other_source() {
            return None;
        }
        let point = at.without_inlined_call().point();
        let (file, base) = self.files.sources.iter().rev().find(|&&(_, base)| base <= point)?;
        let offset = point - base;
        let start = file.line_to_offset(file.offset_to_line(offset)) as usize;
        let line = file.text.get(start..)?.lines().next().unwrap_or("");
        Some((line.to_owned(), file.column(offset)))
    }

    fn error_count(&self) -> (usize, usize) {
        (self.diags.items.len(), self.late.expansions.len())
    }

    fn repeat_errors(&mut self, (diags, expansions): (usize, usize)) {
        self.diags.items.extend_from_within(diags..);
        self.late.expansions.extend_from_within(expansions..);
    }

    fn errors_since(&mut self, (diags, expansions): (usize, usize)) -> CheckedErrors {
        let errors = self.diags.items.drain(diags..).filter(|d| d.level == syntax::diag::Level::Error);
        let errors = errors.count();
        let reported = self.late.expansions.split_off(expansions).into_iter();
        let reported = reported.map(|e| CodeError { at: e.at, message: e.text, kind: ErrorKind::Typer });
        (reported.len() == errors).then(|| reported.collect())
    }

    fn typed_code(
        &mut self,
        lent: Lent<'_>,
        code: &str,
        (ctx, at): (Ctx, Span),
    ) -> Result<TNodeId, CheckedErrors> {
        let (u, tpd, names, fresh) = lent;
        self.swap_lent((&mut *u, &mut *tpd, &mut *names, &mut *fresh));
        let refused_before = self.unsupported.is_some();
        let outer = self.enter_file(self.file_of(at));
        let typed = catch_unwind(AssertUnwindSafe(|| self.typed_code_in(code, ctx)));
        self.enter_file(outer);
        if let Some(r) = self.unsupported.as_mut().filter(|_| !refused_before) {
            r.error = None;
            if r.at.is_in_other_source() {
                r.at = at;
            }
        }
        self.swap_lent((u, tpd, names, fresh));
        typed.unwrap_or_else(|panic| resume_unwind(panic))
    }

    fn inline_def(&mut self, lent: Lent<'_>, meth: SymbolId) -> Result<Option<TNodeId>, Refusal> {
        self.on_lent(lent, |t| t.unit_inline_def(meth))
    }

    fn macro_children(&mut self, lent: Lent<'_>, s: SymbolId) -> Result<Vec<SymbolId>, Refusal> {
        self.on_lent(lent, |t| t.mirror_children(s))
    }

    fn expand_macro(&mut self, lent: Lent<'_>, call: &MacroCall) -> Result<Expanded, MacroError> {
        let module = lent.0.module_class(call.receiver);
        let defined_here = [Some(call.receiver), module].into_iter().flatten().any(|s| self.is_of_run(s));
        let calling = if call.expansion.exists() { call.expansion } else { call.span };
        if defined_here && !lent.0.compiles_scala_library() {
            return Err(self.suspended_at(calling));
        }
        let at = match call.span.is_in_other_source() && call.expansion.exists() {
            true => call.expansion,
            false => call.span,
        };
        let after_typer = !call.while_typing;
        let expanded = self
            .with_macros(lent, (at, after_typer), |m, lent, annotations| m.expand(lent, call, annotations));
        self.suspending(expanded, calling)
    }

    fn annotations(&self, s: SymbolId) -> Vec<TNodeId> {
        self.syms.annotations.get(&s).cloned().unwrap_or_default()
    }

    fn copied_symbol(&mut self, s: SymbolId, copy: SymbolId) {
        self.syms.copy_origins.insert(copy, s);
        if let Some(annots) = self.syms.annotations.get(&s).cloned() {
            self.syms.annotations.insert(copy, annots);
        }
    }

    fn expand_annotation(&mut self, lent: Lent<'_>, call: &AnnotationCall) -> Result<Expanded, MacroError> {
        let class = lent.0.class_symbol(lent.1.tpe(call.annotation));
        if class.is_some_and(|c| self.is_of_run(c)) {
            return Err(self.suspended_at(call.span));
        }
        let expanded = self.with_macros(lent, (call.span, false), |m, lent, annotations| {
            m.expand_annotation(lent, call, annotations)
        });
        self.suspending(expanded, call.span)
    }

    fn failed_inlines(&mut self) -> Option<&mut crate::typer::FailedInlines> {
        Some(&mut self.history.failed_inlines)
    }

    fn refusal_mark(&self) -> Option<crate::typer::RefusalMark> {
        Some(Typer::refusal_mark(self))
    }

    fn restore_refusals(&mut self, mark: crate::typer::RefusalMark) {
        Typer::restore_refusals(self, mark);
    }
}

impl Typer<'_> {
    /// Determines whether the run's sources define `s`.
    fn is_of_run(&self, s: SymbolId) -> bool {
        self.syms.def_trees.contains_key(&s)
    }

    /// Records that the macro call at `at` suspends its file, and returns that refusal; one in
    /// the code of `typeChecks` is recorded where the inlining places it, at the call in the file.
    fn suspended_at(&mut self, at: Span) -> MacroError {
        if !at.is_in_other_source() {
            self.unsupported_at(at, crate::inlining::SUSPENDED);
        }
        MacroError::Unsupported(crate::inlining::SUSPENDED.into())
    }

    /// Records that the macro call at `at` suspends its file if `expanded` is that refusal.
    fn suspending(
        &mut self,
        expanded: Result<Expanded, MacroError>,
        at: Span,
    ) -> Result<Expanded, MacroError> {
        match expanded {
            Err(MacroError::Unsupported(r)) if r.kind == RefusalKind::Suspended => Err(self.suspended_at(at)),
            expanded => expanded,
        }
    }

    /// What `run` answers with the unit's annotations typed, as `PostTyper` keeps them if
    /// `after_typer`; a refusal at `span` recorded, but one that suspends the file.
    fn with_macros(
        &mut self,
        (u, tpd, names, fresh): Lent<'_>,
        (span, after_typer): (Span, bool),
        run: impl FnOnce(&mut dyn Macros, Lent<'_>, &Annotations) -> Result<Expanded, MacroError>,
    ) -> Result<Expanded, MacroError> {
        if self.macros.is_some() {
            self.swap_lent((&mut *u, &mut *tpd, &mut *names, &mut *fresh));
            let typed = catch_unwind(AssertUnwindSafe(|| self.typed_annotations()));
            self.swap_lent((&mut *u, &mut *tpd, &mut *names, &mut *fresh));
            typed.unwrap_or_else(|panic| resume_unwind(panic));
        }
        let kept: Option<Annotations> = after_typer.then(|| {
            let all = self.syms.annotations.iter();
            all.map(|(&s, trees)| (s, post_typer_annotations(u, tpd, s, trees.clone()))).collect()
        });
        let annotations = kept.as_ref().unwrap_or(&self.syms.annotations);
        let mut expanded = match self.macros.as_deref_mut() {
            Some(macros) => run(macros, (u, tpd, names, fresh), annotations),
            None => Err(MacroError::Unsupported(MacroRefusal::gap("macro call"))),
        };
        if let Ok(e) = &mut expanded {
            for (cls, annots) in std::mem::take(&mut e.annotations) {
                self.syms.annotations.entry(cls).or_default().extend(annots);
            }
        }
        if let Err(MacroError::Unsupported(refusal)) = &expanded
            && refusal.kind != RefusalKind::Suspended
        {
            self.record_refusal(span, |_| refusal.at(span));
        }
        expanded
    }
}
