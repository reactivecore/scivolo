//! Implicit searches and candidates tried, each as a trial of the typer's state.

use super::super::refusal::Refusal;
use super::super::{Typer, state::TyperMark};
use super::candidates::Candidate;
use super::eligibility::{Eligibility, Proto};
use super::history::STALE;
use super::misfits::OTHER_TYPE;
use super::ranking::most_specific;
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

/// What trying the best candidate of a group first gave.
pub enum BestFirst {
    Found(TNodeId),
    /// This candidate does not fit.
    Failed(Candidate),
    /// Not tried, or its success not decisive.
    Skipped,
}

impl Typer<'_> {
    /// Whether an implicit argument of type `pt` exists at `at` in `ctx`, the constraint unchanged.
    pub fn implicit_exists(&mut self, pt: TypeId, at: Span, ctx: Ctx, depth: u32) -> Result<bool, Refusal> {
        self.search_succeeds(ImplicitSearch::new(pt, at, ctx, depth, Vec::new()))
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
        let (result, clean, linked) = self.speculatively(f);
        match result {
            _ if !clean => Err(NESTED_OUTSIDE),
            _ if linked => Err(STALE),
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
        let search = ImplicitSearch::new(pt, at, ctx, 0, Vec::new());
        let (result, clean, linked) = self.speculatively(|t| {
            if shallow && !Eligibility::new(Proto::Value(pt)).candidate_kind(t, c).is_eligible() {
                return Err(OTHER_TYPE);
            }
            search.tried(t, c, shallow)
        });
        match result {
            _ if !clean || linked => None,
            Ok(_) => Some(true),
            Err(r) if r == OTHER_TYPE || !shallow && r.is_misfit() => Some(false),
            Err(_) => None,
        }
    }

    /// Runs `f` as the trial of an implicit search and abandons it (`TyperMark::abandon_search`),
    /// with the diagnostics of the candidates that expanded in it; gives its result, whether it
    /// recorded no refusal, and whether it changed the dictionary.
    pub fn speculatively<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> (T, bool, bool) {
        let before = TyperMark::trial(self);
        let result = f(self);
        let (clean, linked) = (!before.reports.recorded(self), before.linked(self));
        let diags = before.reports.diags();
        before.abandon_search(self);
        if self.around_search.is_some() {
            self.retract_diags(diags);
        }
        (result, clean, linked)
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

impl ImplicitSearch {
    /// The candidate of `group`, those whose types fit, that ranks above all others, tried and
    /// kept if it succeeds, the others skipped (dotty's `rank`).
    pub fn best_first(&self, t: &mut Typer<'_>, group: &[Candidate]) -> Result<BestFirst, Refusal> {
        let Some(best) = most_specific(t, group, self.ctx) else { return Ok(BestFirst::Skipped) };
        self.committed(t, best, group.len() == 1)
    }

    /// The first candidate of `group` that succeeds, its changes to the constraint kept, the
    /// others before it skipped (dotty's `rank` of a coherent search); `None` if none fits.
    pub fn first_fitting(&self, t: &mut Typer<'_>, group: &[Candidate]) -> Result<Option<TNodeId>, Refusal> {
        for &c in group {
            if let BestFirst::Found(tree) = self.committed(t, c, true)? {
                return Ok(Some(tree));
            }
        }
        Ok(None)
    }

    /// Tries candidate `c` and commits its success, one that changed the dictionary of by-name
    /// implicits only if `linking`; abandons any other try, skipped if it succeeded. Refuses a try
    /// that met a construct outside the subset, or did not fit and changed the dictionary.
    fn committed(&self, t: &mut Typer<'_>, c: Candidate, linking: bool) -> Result<BestFirst, Refusal> {
        complete_candidate(t, c)?;
        let before = TyperMark::trial(t);
        let result = self.tried(t, c, false);
        let (clean, linked) = (!before.reports.recorded(t), before.linked(t));
        let outcome = match result {
            _ if !clean => Err(CANDIDATE_OUTSIDE),
            Ok(tree) if linking || !linked => {
                before.commit();
                return Ok(BestFirst::Found(tree));
            }
            Ok(_) => Ok(BestFirst::Skipped),
            Err(r) if r.is_misfit() && linked => Err(STALE),
            Err(r) if r.is_misfit() => Ok(BestFirst::Failed(c)),
            Err(r) => Err(r),
        };
        before.abandon_search(t);
        outcome
    }
}
