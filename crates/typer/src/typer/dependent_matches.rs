// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Matches typed against a match type of the same shape (dotty's `isMatchTypeShaped`,
//! `typedDependentMatchFinish`, `instantiateMatchTypeProto`).

use super::trial::Trial;
use super::{Pt, Typer};
use crate::ctx::{Ctx, Level, Mode};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Tree};
use tasty::{ANY, NameId, Type, TypeId};

impl Typer<'_> {
    /// The cases of match type `pt` if a match in `ctx` on `sel`, its type widened to `selector`,
    /// with cases `cases` has its shape: as many cases, no guards, typed or wildcard patterns of
    /// the types of its patterns in the same order, the selector within the scrutinee.
    pub fn dependent_match_cases(
        &mut self,
        pt: Pt,
        (sel, selector): (TNodeId, TypeId),
        cases: &[NodeId],
        ctx: Ctx,
    ) -> Option<Vec<TypeId>> {
        let Pt::Type(pt) = pt else { return None };
        let m = self.u.underlying_match(pt)?;
        let Type::Match { scrutinee, cases: case_types, .. } = *self.u.ty(m) else {
            return None;
        };
        let case_types = self.u.types_of(case_types).to_vec();
        if case_types.len() != cases.len() || !cases.iter().all(|&c| self.is_dependent_case_shape(c)) {
            return None;
        }
        let sel_tpe = self.tpd.tpe(sel);
        let shaped = self.u.is_subtype(sel_tpe, scrutinee)
            && cases.iter().zip(&case_types).all(|(&c, &case)| self.has_case_pattern(c, case, selector, ctx));
        shaped.then_some(case_types)
    }

    /// Whether the pattern of case `c` of a match in `ctx` on a value of type `selector`, typed on
    /// trial, has the type of the pattern of match type case `case`, as `_: (h *: t)` of
    /// `case h *: t => …`; also if the pattern is tested by a given or is refused, as `_: S[n]`.
    fn has_case_pattern(&mut self, c: NodeId, case: TypeId, selector: TypeId, ctx: Ctx) -> bool {
        let Tree::CaseDef { pat, .. } = *self.ast.tree(c) else { return false };
        let (trial, before) = (Trial::start(self), self.constraint.attempt());
        let same = self.in_gadt_case(|t| {
            let level = t.levels.push(Some(ctx.level), Level::Scope(Vec::new()));
            t.gadt.open_at(t.u, level, None);
            let pat_ctx = Ctx { level, mode: ctx.mode.with(Mode::PATTERN), ..ctx };
            let pat = t.typed(pat, Pt::Type(selector), pat_ctx);
            let unbound = match *t.tpd.tree(pat) {
                T::Bind { body, .. } => body,
                _ => pat,
            };
            !matches!(t.tpd.tree(unbound), T::Typed { .. } | T::Ident { .. })
                || t.dependent_case_body_pt(pat, case).is_some()
        });
        let same = same || trial.refused(self);
        self.constraint.abandon(before);
        trial.rollback(self);
        same
    }

    /// Whether case `c` has no guard and a pattern `x: T`, `x @ (_: T)` or `_`.
    fn is_dependent_case_shape(&self, c: NodeId) -> bool {
        let Tree::CaseDef { pat, guard: None, .. } = *self.ast.tree(c) else { return false };
        let pat = match *self.ast.tree(pat) {
            Tree::Bind { body, .. } => body,
            _ => pat,
        };
        match self.ast.tree(pat) {
            Tree::Typed { .. } => true,
            Tree::Ident { name } => self.text(name.name) == nme::WILDCARD,
            _ => false,
        }
    }

    /// The expected type of the body of a case with typed pattern `pat` against match type case
    /// `case`, its type variables those `pat` binds; `None` if the patterns differ.
    pub fn dependent_case_body_pt(&mut self, pat: TNodeId, case: TypeId) -> Option<TypeId> {
        let pat = match *self.tpd.tree(pat) {
            T::Bind { body, .. } => body,
            _ => pat,
        };
        let pat_tpe = match *self.tpd.tree(pat) {
            T::Typed { tpt, .. } => self.tpd.tpe(tpt),
            T::Ident { .. } => ANY,
            _ => return None,
        };
        let case = match *self.u.ty(case) {
            Type::Lambda { binder, params, result } => {
                let names: Vec<NameId> = self.u.params_of(params).iter().map(|&(n, _)| n).collect();
                let mut bound = Vec::new();
                self.pattern_types(pat, &mut bound, false);
                if bound.len() != names.len() {
                    return None;
                }
                let args: Vec<TypeId> =
                    bound.iter().map(|&(s, _)| self.u.intern_type(Type::Sym(None, s))).collect();
                self.u.subst(result, binder, &names, &args)
            }
            _ => case,
        };
        let Type::MatchCase(case_pat, body) = *self.u.ty(case) else { return None };
        let same = self.u.is_subtype(pat_tpe, case_pat) && self.u.is_subtype(case_pat, pat_tpe);
        same.then_some(body)
    }

    /// Case body `body` of a dependent match, typed against `pt`, ascribed `pt` if its type
    /// refers to the pattern's variables.
    pub fn dependent_case_body(&mut self, body: TNodeId, pt: TypeId) -> Option<TNodeId> {
        let tpe = self.tpd.tpe(body);
        let tpe = self.fully_defined_as(tpe, true).ok()?;
        self.u.is_subtype(tpe, pt).then(|| self.ascribed(body, pt))
    }
}
