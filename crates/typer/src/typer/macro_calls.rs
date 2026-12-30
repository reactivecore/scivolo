//! Macro calls as the typer hands them to the runner of macro implementations: run with the
//! unit's annotations, or suspending their file for a macro implementation or class of the run
//! (dotty's `CompilationUnit.suspend`).

use super::implicits::{CANDIDATE_OUTSIDE, NESTED_OUTSIDE};
use super::{Refusal, RefusalKind, Typer};
use crate::ctx::Ctx;
use crate::inlining::{Annotations, Expanded, Lent, MacroError, MacroRefusal, Macros, SUSPENDED};
use crate::pickle::post_typer_annotations;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use syntax::ast::{NodeId, Span};
use tasty::SymbolId;

impl Typer<'_> {
    /// Determines whether the run's sources define `s`.
    pub fn is_of_run(&self, s: SymbolId) -> bool {
        self.syms.def_trees.contains_key(&s)
    }

    /// Records that `tree` defines `s`, for a macro's `Symbol.pos` (dotty's `Symbol.coord`).
    pub fn record_definition_point(&mut self, s: SymbolId, tree: NodeId) {
        let span = self.ast.span(tree);
        if span.exists() {
            self.u.set_definition_point(s, span.point());
        }
    }

    /// Records that the macro call at `at` suspends its file, and returns that refusal; one in
    /// the code of `typeChecks` is recorded where the inlining places it, at the call in the file.
    /// Unless the expansion has a `fixed_type`, the file is one of `retyping_suspensions`.
    pub fn suspended_at(&mut self, at: Span, fixed_type: bool) -> MacroError {
        if !at.is_in_other_source() {
            self.unsupported_at(at, SUSPENDED);
            if !fixed_type {
                self.retyping_suspensions.push(self.file_of(at));
            }
        }
        MacroError::Unsupported(SUSPENDED.into())
    }

    /// Records that the macro call at `at` suspends its file if `expanded` is that refusal, as
    /// `suspended_at` does.
    pub fn suspending(
        &mut self,
        expanded: Result<Expanded, MacroError>,
        at: Span,
        fixed_type: bool,
    ) -> Result<Expanded, MacroError> {
        match expanded {
            Err(MacroError::Unsupported(r)) if r.kind == RefusalKind::Suspended => {
                Err(self.suspended_at(at, fixed_type))
            }
            expanded => expanded,
        }
    }

    /// Makes the refusal `r` of an implicit search in `ctx` the suspension of its file if a macro of
    /// a candidate that expanded in the search suspends it.
    pub fn refused_search(&self, r: Refusal, ctx: Ctx) -> Refusal {
        let undone = self.undone_unsupported.as_ref().map(|r| r.kind);
        let of_candidate = ctx.after_typer && matches!(r, CANDIDATE_OUTSIDE | NESTED_OUTSIDE);
        if of_candidate && undone == Some(RefusalKind::Suspended) { SUSPENDED } else { r }
    }

    /// What `run` answers with the unit's annotations typed, as `PostTyper` keeps them if `at`
    /// says the call expands after the typer; a refusal recorded at the span of `at`, but one that
    /// suspends the file.
    pub fn with_macros(
        &mut self,
        lent: Lent<'_>,
        at: (Span, bool),
        run: impl FnOnce(&mut dyn Macros, Lent<'_>, &Annotations) -> Result<Expanded, MacroError>,
    ) -> Result<Expanded, MacroError> {
        let ((u, tpd, names, fresh), (span, after_typer)) = (lent, at);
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
