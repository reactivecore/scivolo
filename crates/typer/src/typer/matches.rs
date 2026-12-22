// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Matches `sel match { cases }` and their cases (dotty's `typedMatch`, `typedCase`).

use super::{Pt, Typer};
use crate::ctx::{Ctx, Level, Mode};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::tree::MatchKind;
use syntax::ast::{Attrs, List, NodeId, Tree};
use tasty::{NOTHING, SymbolId, Type, TypeId};

impl Typer<'_> {
    pub fn typed_match(
        &mut self,
        id: NodeId,
        selector: Option<NodeId>,
        cases: List,
        kind: MatchKind,
        pt: Pt,
        ctx: Ctx,
    ) -> TNodeId {
        let Some(selector) = selector else {
            if kind == MatchKind::Inline {
                return self.typed_summon_from(id, cases, pt, ctx);
            }
            return self.typed_case_lambda(id, cases, pt, ctx);
        };
        if kind == MatchKind::Inline {
            self.check_in_inline_context("inline match", self.ast.span(id), ctx);
        }
        let sel = self.typed(selector, Pt::Any, ctx);
        let repeated = self.tpd.sym(sel).and_then(|s| self.syms.repeated_params.get(&s).copied());
        let sel_tpe = self.tpd.tpe(sel);
        self.complete_named_type_members(sel_tpe, sel_tpe);
        let sel_tpe = match self.fully_defined_as(sel_tpe, true) {
            Ok(t) => t,
            Err(what) => return self.unsupported(id, what),
        };
        let constant = matches!(self.u.ty(sel_tpe), Type::Constant(..) | Type::Str(_));
        let sel_tpe = match repeated {
            Some(annotated) => annotated,
            None if constant => sel_tpe,
            None => self.widened_selector(sel_tpe),
        };
        let case_pt = match pt {
            Pt::Fun(_) | Pt::PolyFun(_) => Pt::Any,
            pt => pt,
        };
        let case_ids = self.ast.items(cases).to_vec();
        let ctx = match kind {
            MatchKind::Inline => ctx.with_mode(ctx.mode.with(Mode::INLINE_CASE)),
            _ => ctx,
        };
        let dependent = self.dependent_match_cases(pt, (sel, sel_tpe), &case_ids, ctx);
        let typed_cases: Vec<TNodeId> = match &dependent {
            Some(case_types) => self.typed_cases(&case_ids, sel, sel_tpe, case_pt, Some(case_types), ctx),
            None => {
                let before = self.before_harmonic();
                let typed = self.typed_cases(&case_ids, sel, sel_tpe, case_pt, None, ctx);
                if typed.is_empty() {
                    return self.unsupported(id, "match without cases");
                }
                match self.harmonic(typed, case_pt, Some(before), ctx) {
                    Ok(h) => h,
                    Err(what) => return self.unsupported(id, what),
                }
            }
        };
        let attrs = self.ast.attrs(selector);
        let unchecked = [Attrs::CHECK_PAT_DEF, Attrs::CHECK_GEN_FROM, Attrs::PARTIAL_CASES];
        if !unchecked.into_iter().any(|a| attrs.contains(a)) {
            super::exhaustivity::Exhaustivity::check(self, sel, &typed_cases, kind);
        }
        self.check_reachability(sel, sel_tpe, &typed_cases, kind);
        let mut bodies: Vec<TypeId> = Vec::new();
        for &c in &typed_cases {
            let T::CaseDef { body, .. } = *self.tpd.tree(c) else { return self.unsupported(id, "case") };
            bodies.push(self.tpd.tpe(body));
        }
        let tpe = bodies.iter().fold(NOTHING, |acc, &b| self.branch_lub(acc, b));
        let pat_def = attrs.contains(Attrs::CHECK_PAT_DEF);
        let sel = if pat_def || attrs.contains(Attrs::CHECK_GEN_FROM) {
            let T::CaseDef { pat, .. } = *self.tpd.tree(typed_cases[0]) else { unreachable!("a case") };
            match self.runtime_checked((sel, self.ast.span(selector)), pat, pat_def) {
                Ok(sel) => sel,
                Err(what) => return self.unsupported(id, what),
            }
        } else {
            sel
        };
        let cases = self.tpd.list(&typed_cases);
        let span = self.ast.span(id);
        let m = self.tpd.node(T::Match { selector: Some(sel), cases, kind }, span, Some(tpe), None);
        match (dependent, pt) {
            (Some(_), Pt::Type(pt)) => {
                let to = self.u.underlying_match(pt).unwrap_or(pt);
                self.type_cast(m, to)
            }
            _ => m,
        }
    }

    /// Case `id` of a match on a value of type `selector`, its body expected to be `pt`; a body
    /// whose type refers to the pattern's variables ascribed a type that does not.
    pub fn typed_case(&mut self, id: NodeId, selector: TypeId, pt: Pt, ctx: Ctx) -> TNodeId {
        self.typed_case_in(id, (None, selector), pt, None, ctx)
    }

    /// `typed_case` against selector `sel` if given, the body expected to be the body of match
    /// type case `case` if given.
    pub fn typed_case_in(
        &mut self,
        id: NodeId,
        (sel, selector): (Option<TNodeId>, TypeId),
        pt: Pt,
        case: Option<TypeId>,
        ctx: Ctx,
    ) -> TNodeId {
        self.in_gadt_case(|t| t.typed_case_under_gadt(id, (sel, selector), pt, case, ctx))
    }

    fn typed_case_under_gadt(
        &mut self,
        id: NodeId,
        (sel, selector): (Option<TNodeId>, TypeId),
        pt: Pt,
        case: Option<TypeId>,
        ctx: Ctx,
    ) -> TNodeId {
        let Tree::CaseDef { pat, guard, body } = *self.ast.tree(id) else {
            return self.unsupported(id, "case");
        };
        let level = self.levels.push(Some(ctx.level), Level::Scope(Vec::new()));
        self.gadt.case_level(self.u, level);
        let cctx = Ctx { level, mode: ctx.mode.without(Mode::INLINE_CASE), ..ctx };
        let first = self.gadt.bound.len();
        let gadt_mark = self.u.gadt().mark();
        let unchecked = sel.is_some_and(|s| self.is_unchecked_selector(s));
        let outer = std::mem::replace(&mut self.pattern.unchecked_selector, unchecked.then_some(selector));
        let pat = self.typed(pat, Pt::Type(selector), cctx.with_mode(ctx.mode.with(Mode::PATTERN)));
        self.pattern.unchecked_selector = outer;
        if self.u.gadt().is_inexact() {
            return self
                .unsupported(id, "GADT parameter inside a union or intersection bound made equal to a type");
        }
        self.gadt.index_binds(self.u, first);
        self.check_duplicate_binds(pat, &mut Vec::new());
        let here = self.constraint.here(self.u);
        let body_pt = case.map(|c| self.dependent_case_body_pt(pat, c));
        let pt = match body_pt {
            Some(Some(b)) => Pt::Type(b),
            Some(None) => return self.unsupported(id, "case pattern other than its match type's"),
            None => pt,
        };
        let boolean = self.boolean();
        let cctx = self.case_ctx(sel, pat, cctx);
        let guard = guard.map(|g| self.typed(g, Pt::Type(boolean), cctx));
        let body_ctx = match guard {
            Some(g) => self.nullable_ctx_if(g, true, cctx),
            None => cctx,
        };
        let typed_body = self.typed(body, pt, body_ctx);
        let mut locals = self.levels.scope_symbols(level);
        let mut types = Vec::new();
        self.pattern_types(pat, &mut types, false);
        locals.extend(types.iter().map(|&(t, _)| t).filter(|t| !locals.contains(t)).collect::<Vec<_>>());
        let opaque: Vec<SymbolId> = match self.is_top(selector) {
            true => Vec::new(),
            false => types
                .iter()
                .filter(|&&(t, known)| !known && !self.pattern.known_types.contains(&t))
                .map(|&(t, _)| t)
                .collect(),
        };
        let body = self.no_local_refs(typed_body, &locals, &opaque, pt);
        let body = match (body, pt) {
            (None, Pt::Type(p)) if case.is_some() => self.dependent_case_body(typed_body, p),
            (body, _) => body,
        };
        let Some(body) = body else {
            return self.unsupported(id, "case type with pattern variables");
        };
        let body = match pt {
            Pt::Type(p) if !matches!(self.u.ty(p), Type::Wildcard(_)) => {
                self.case_body_conforming(body, p, gadt_mark)
            }
            _ => body,
        };
        let bound: Vec<SymbolId> = types.iter().map(|&(t, _)| t).collect();
        let body_type = self.tpd.tpe(body);
        let pt_defined = matches!(pt, Pt::Type(p) if self.is_fully_defined(p));
        if !pt_defined && self.types().any_var_bounds_refer_to(body_type, &bound) {
            let leveled = self.constraint.leveled(self.u, body_type, here);
            let body_type = self.zonk(body_type);
            if !leveled || self.types().var_bounds_refer_to(body_type, &bound) {
                return self.unsupported(id, "case type inferred from a type its pattern binds");
            }
        }
        self.gadt.record_case(self.u, pat);
        let span = self.ast.span(id);
        self.tpd.node(T::CaseDef { pat, guard, body }, span, None, None)
    }
}
