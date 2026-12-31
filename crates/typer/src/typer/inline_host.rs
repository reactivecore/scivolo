//! The typer as the host of inline expansions: it lends them its trees and tables, records the
//! context of each inline call and searches implicit arguments for them.

use super::deferred_errors::NotedText;
use super::implicits::{
    OTHER_ELEMENTS, search_explanation, summoned_expansion_failure_text, summoned_not_found_text,
    summoned_unsynthesized_text,
};
use super::refusal_errors::MISSING_GIVEN;
use super::{Refusal, RefusalKind, Typer, errors};
use crate::ctx::{Ctx, Level, Mode};
use crate::inlining::{
    AnnotationCall, AroundSearch, CheckedCall, CheckedErrors, CodeError, ErrorKind, Expanded, Host,
    ImportSelector, Inlining, Lent, MacroCall, MacroError, OverloadedCall,
};
use crate::tpd::{TNodeId, Tree as T};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use syntax::ast::Span;
use syntax::diag::{Message, Pass, ReportedAt};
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

    /// Records `ctx`, views tried again in it, as the context of `tree` if it is a call of an inline
    /// method with all its arguments, outside an inline method; of a block's result only if it has no
    /// context yet.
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
            self.inline_ctxs.insert(tree, ctx.outside_candidate());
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

    /// Swaps the typer's universe, trees, names and fresh names with the lent ones.
    pub fn swap_lent(&mut self, lent: Lent<'_>) {
        let (u, tpd, names, fresh) = lent;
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

    fn instantiated(&mut self, u: &mut Universe, t: TypeId) -> TypeId {
        std::mem::swap(&mut *self.u, u);
        let zonked = self.zonk(t);
        std::mem::swap(&mut *self.u, u);
        u.map_type(zonked, &mut |u, part| {
            Some(super::skolem_unions::without_repeated_parts(u, part)).filter(|&joined| joined != part)
        })
    }

    fn check_macros(&self, at: Span) -> bool {
        self.files.cfgs.get(Typer::file_of(self, at)).is_some_and(|c| c.check_macros)
    }

    fn checked_call(&self) -> CheckedCall {
        self.checked_call.clone()
    }

    fn set_checked_call(&mut self, call: CheckedCall) -> CheckedCall {
        std::mem::replace(&mut self.checked_call, call)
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

    fn inlining_phase_ctx(&mut self, lent: Lent<'_>, ctx: Ctx) -> Ctx {
        self.on_lent(lent, |t| Typer::inlining_phase_ctx(t, ctx))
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
        self.history.failed_inlines.start_search();
        let found =
            catch_unwind(AssertUnwindSafe(|| match self.implicit_arg_ignoring((pt, ignored), at, ctx) {
                Ok(t) if !force => self.define_tree_since(t, first_var).map(|()| Some(t)),
                Ok(t) => self.define_tree(t).map(|()| Some(t)),
                Err(r) if r.is_misfit() && r != OTHER_ELEMENTS => Ok(None),
                Err(r) => Err(self.refused_search(r, ctx)),
            }));
        self.swap_lent((u, tpd, names, fresh));
        found.unwrap_or_else(|panic| resume_unwind(panic))
    }

    fn search_explanation(&mut self, lent: Lent<'_>, pt: TypeId, ambiguous: bool) -> String {
        self.on_lent(lent, |t| search_explanation(t, pt, ambiguous))
    }

    fn missing_summoned(&mut self, lent: Lent<'_>, pt: TypeId, (at, inner): (Span, Span), ctx: Ctx) -> bool {
        let (u, tpd, names, fresh) = lent;
        self.swap_lent((&mut *u, &mut *tpd, &mut *names, &mut *fresh));
        let reported = catch_unwind(AssertUnwindSafe(|| {
            if !self.derives_nothing(ctx) {
                return false;
            }
            let noted = if inner.exists() { inner } else { at };
            let known = summoned_expansion_failure_text(self, pt, ctx);
            let known = known.or_else(|| summoned_unsynthesized_text(self, pt, noted, ctx));
            let known = known.or_else(|| summoned_not_found_text(self, pt));
            let text = known.unwrap_or_else(|| MISSING_GIVEN.text.to_owned());
            self.late.expansions.push(NotedText { at: noted, text: text.clone() });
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
            if self.u.is_class_named(required, crate::defn::UNIT) {
                return Ok(self.discarded(arg, at));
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

    fn inlined_error(&mut self, at: Span, inner: Span, msg: Message) {
        let noted = if inner.exists() { inner } else { at };
        self.late.expansions.push(NotedText { at: noted, text: msg.text.clone() });
        self.inlined_error_at(at, inner, msg);
    }

    fn warning(&mut self, at: Span, msg: String, call: Span, nowarn_at: Option<&[Span]>) {
        let from = self.diags.items.len();
        self.warning_at(at, msg);
        if let (Some(spans), Some(d)) =
            (nowarn_at, self.diags.items.get_mut(from).filter(|d| d.offset.is_some()))
        {
            if let Some(inner) = spans.first().filter(|s| s.exists()) {
                d.logged = (inner.start(), inner.end());
            }
            let own = spans.iter().map(|s| s.without_inlined_call()).filter(|s| !s.is_in_other_source());
            d.nowarn_at = Some(own.map(|s| (s.start(), s.end())).collect());
        }
        let file = Typer::file_of(self, call);
        self.diags.mark_reported(from, ReportedAt { pass: Pass::Inlining, file });
    }

    fn has_errors(&self) -> bool {
        self.diags.has_errors()
    }

    fn file_of(&self, at: Span) -> usize {
        Typer::file_of(self, at)
    }

    fn lacks_bodies(&self, at: Span) -> bool {
        self.files.stubbed.binary_search(&Typer::file_of(self, at)).is_ok()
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

    fn errors_reported(&self, from: usize) -> usize {
        let since = self.diags.items.get(from..).unwrap_or_default();
        since.iter().filter(|d| d.level == syntax::diag::Level::Error).count()
    }

    fn repeat_errors(&mut self, (diags, expansions): (usize, usize)) {
        self.diags.items.extend_from_within(diags..);
        self.late.expansions.extend_from_within(expansions..);
    }

    fn errors_since(&mut self, (diags, expansions): (usize, usize)) -> CheckedErrors {
        let all = self.errors_reported(diags);
        self.retract_checked_code_diags(diags);
        let errors = all - self.errors_reported(diags);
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
                let calling = self.checked_call.calling.filter(|_| r.kind == RefusalKind::Suspended);
                r.at = calling.unwrap_or(at);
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

    fn complete_for_macro(&mut self, lent: Lent<'_>, s: SymbolId) {
        self.on_lent(lent, |t| t.complete(s));
    }

    fn overloaded(
        &mut self,
        lent: Lent<'_>,
        call: &OverloadedCall,
        in_call: (Span, Option<Ctx>),
    ) -> Result<Option<SymbolId>, Refusal> {
        self.on_lent(lent, |t| t.chosen_for_macro(call, in_call))
    }

    fn sam_for_macro(&mut self, lent: Lent<'_>, function: TypeId, formal: TypeId) -> Option<TypeId> {
        self.on_lent(lent, |t| t.sam_parent(function, formal))
    }

    fn expand_macro(&mut self, lent: Lent<'_>, call: &MacroCall) -> Result<Expanded, MacroError> {
        let module = lent.0.module_class(call.receiver);
        let defined_here = [Some(call.receiver), module].into_iter().flatten().any(|s| self.is_of_run(s));
        let calling = if call.expansion.exists() { call.expansion } else { call.span };
        if defined_here && !lent.0.compiles_scala_library() {
            return Err(self.suspended_at(calling, call.fixed_type));
        }
        let at = match call.span.is_in_other_source() && call.expansion.exists() {
            true => call.expansion,
            false => call.span,
        };
        let after_typer = !call.while_typing;
        let expanded = self
            .with_macros(lent, (at, after_typer), |m, lent, annotations| m.expand(lent, call, annotations));
        self.suspending(expanded, calling, call.fixed_type)
    }

    fn annotations(&self, s: SymbolId) -> Vec<TNodeId> {
        self.syms.annotations.get(&s).cloned().unwrap_or_default()
    }

    fn check_expanded_classes(&mut self, lent: Lent<'_>, classes: &[SymbolId], (at, checked): (Span, bool)) {
        self.on_lent(lent, |t| t.check_expanded_classes(classes, at, checked));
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
            return Err(self.suspended_at(call.span, false));
        }
        let expanded = self.with_macros(lent, (call.span, false), |m, lent, annotations| {
            m.expand_annotation(lent, call, annotations)
        });
        self.suspending(expanded, call.span, false)
    }

    fn swap_around_search(&mut self, around: Option<Box<AroundSearch>>) -> Option<Box<AroundSearch>> {
        std::mem::replace(&mut self.around_search, around)
    }

    fn refusal_mark(&self) -> Option<crate::typer::RefusalMark> {
        Some(Typer::refusal_mark(self))
    }

    fn restore_refusals(&mut self, mark: crate::typer::RefusalMark) {
        Typer::restore_refusals(self, mark);
    }
}
