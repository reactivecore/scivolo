//! Implicit searches and candidates tried, each as a trial of the typer's state.

use super::super::refusal::Refusal;
use super::super::{Typer, state::TyperMark};
use super::candidates::Candidate;
use super::eligibility::{Eligibility, Proto};
use super::misfits::DIVERGING;
use super::search::ImplicitSearch;
use crate::ctx::Ctx;
use crate::symbols::Completion;
use crate::tpd::TNodeId;
use syntax::ast::Span;
use tasty::TypeId;

/// The refusal of a candidate whose attempt met a construct outside the subset.
pub const CANDIDATE_OUTSIDE: Refusal = Refusal::gap("implicit candidate outside the subset");
/// The refusal of a nested search that met a construct outside the subset.
pub const NESTED_OUTSIDE: Refusal = Refusal::gap("nested implicit search outside the subset");

impl Typer<'_> {
    /// Whether an implicit argument of type `pt` exists at `at` in `ctx`, the constraint unchanged.
    pub fn implicit_exists(&mut self, pt: TypeId, at: Span, ctx: Ctx, depth: u32) -> Result<bool, Refusal> {
        self.search_succeeds(ImplicitSearch::new(pt, at, ctx, depth, Vec::new()))
    }

    /// Finds an implicit argument of type `pt` at `at` in `ctx` and keeps what finding it constrains;
    /// `None`, and nothing changed, if there is none.
    pub fn implicit_found(
        &mut self,
        pt: TypeId,
        at: Span,
        ctx: Ctx,
        depth: u32,
    ) -> Result<Option<TNodeId>, Refusal> {
        let before = TyperMark::trial(self);
        let result = self.implicit_arg(pt, at, ctx, depth);
        let clean = !before.reports.recorded(self);
        match result {
            Ok(arg) if clean => {
                before.commit();
                return Ok(Some(arg));
            }
            _ => before.abandon_search(self),
        }
        match result {
            _ if !clean => Err(NESTED_OUTSIDE),
            Err(r) if !r.is_misfit() => Err(r),
            _ => Ok(None),
        }
    }

    /// Whether `search` finds an argument, the constraint unchanged.
    pub fn search_succeeds(&mut self, search: ImplicitSearch) -> Result<bool, Refusal> {
        self.trial_succeeds(|t| search.run(t))
    }

    /// Whether the implicit search `f` runs finds an argument, the constraint unchanged.
    pub fn trial_succeeds(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<TNodeId, Refusal>,
    ) -> Result<bool, Refusal> {
        let (result, clean) = self.speculatively(f);
        match result {
            _ if !clean => Err(NESTED_OUTSIDE),
            Ok(_) => Ok(true),
            Err(r) if r.is_misfit() => Ok(false),
            Err(r) => Err(r),
        }
    }

    /// Tells whether candidate `c` gives an argument of type `pt` at `at` in `ctx`, only its
    /// type compared if `shallow` (dotty's `shallowTest`, else its `deepTest`, for a `c` that passed
    /// the shallow one); `None` where the attempt is refused or fails otherwise than by not fitting.
    pub fn candidate_passes(
        &mut self,
        (pt, c): (TypeId, Candidate),
        (at, ctx): (Span, Ctx),
        shallow: bool,
    ) -> Option<bool> {
        if shallow {
            return Some(Eligibility::new(Proto::Value(pt)).candidate_kind(self, c).is_eligible());
        }
        let search = ImplicitSearch::new(pt, at, ctx, 0, Vec::new());
        let (result, clean) = self.speculatively(|t| match search.diverges(t, c)? {
            true => Err(DIVERGING),
            false => search.tried(t, c),
        });
        match result {
            _ if !clean => None,
            Ok(_) => Some(true),
            Err(r) if r.is_misfit() => Some(false),
            Err(_) => None,
        }
    }

    /// Runs `f` as the trial of an implicit search and abandons it (`TyperMark::abandon_search`),
    /// with the diagnostics of the candidates that expanded in it; gives its result and whether it
    /// recorded no refusal.
    pub fn speculatively<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> (T, bool) {
        let before = TyperMark::trial(self);
        let result = f(self);
        let clean = !before.reports.recorded(self);
        let diags = before.reports.diags();
        before.abandon_search(self);
        if self.around_search.is_some() {
            self.retract_diags(diags);
        }
        (result, clean)
    }
}

/// Completes the definition of candidate `c` outside any attempt on it (dotty's
/// `completeInCreationContext`); `Err` if it is being completed.
pub fn complete_candidate(t: &mut Typer<'_>, c: Candidate) -> Result<(), Refusal> {
    if matches!(t.syms.completions.get(&c.sym), Some(Completion::Completing(_))) {
        return Err(Refusal::gap("implicit candidate whose definition is being completed"));
    }
    t.complete(c.sym);
    Ok(())
}
