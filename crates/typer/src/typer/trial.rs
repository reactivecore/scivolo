//! The reports of a trial (an overload alternative, a view, an extension method), undone if it
//! fails.

use super::{Refusal, Typer, report::RefusalMark};
use syntax::diag::{ErrorMessageId, Level};

/// The reports before a trial: the diagnostics and the refusal mark (dotty's `TyperState` of
/// `tryEither`). An error fails the trial; a refusal that is no error's refuses it.
#[derive(Clone, PartialEq)]
pub struct Trial {
    diags: usize,
    refusals: RefusalMark,
}

impl Trial {
    /// Records the reports before a trial.
    pub fn start(t: &Typer<'_>) -> Self {
        Trial { diags: t.diags.items.len(), refusals: t.refusal_mark() }
    }

    /// Tells whether the trial reported an error or recorded a refusal.
    pub fn failed(&self, t: &Typer<'_>) -> bool {
        self.erred(t) || self.recorded(t)
    }

    /// Tells whether the trial reported an error.
    pub fn erred(&self, t: &Typer<'_>) -> bool {
        let reported = t.diags.items.get(self.diags..).unwrap_or_default();
        reported.iter().any(|d| d.level == Level::Error)
    }

    /// Tells whether the trial recorded a refusal or an error (`Typer::unsupported` changed).
    pub fn recorded(&self, t: &Typer<'_>) -> bool {
        t.unsupported != self.refusals.recorded
    }

    /// Tells whether the first error the trial reported is dotty's `code`.
    pub fn first_error_is(&self, t: &Typer<'_>, code: ErrorMessageId) -> bool {
        let reported = t.diags.items.get(self.diags..).unwrap_or_default();
        let first = reported.iter().find(|d| d.level == Level::Error);
        first.is_some_and(|d| d.id.is_some_and(|id| id.code == code))
    }

    /// Tells whether the trial recorded `what` first.
    pub fn recorded_as(&self, t: &Typer<'_>, what: Refusal) -> bool {
        self.recorded(t) && t.unsupported.as_ref().is_some_and(|r| r.is(what))
    }

    /// Tells whether the trial was refused: it recorded a refusal that is no error's, so it is
    /// kept, as dotty's trial may succeed.
    pub fn refused(&self, t: &Typer<'_>) -> bool {
        self.recorded(t) && t.unsupported.as_ref().is_some_and(|r| !r.is_error())
    }

    /// Tells whether an error was reported or recorded, or a refusal recorded, between `self` and
    /// `later`, a trial started after it.
    pub fn failed_before(&self, later: &Trial, t: &Typer<'_>) -> bool {
        let reported = t.diags.items.get(self.diags..later.diags).unwrap_or_default();
        self.refusals != later.refusals || reported.iter().any(|d| d.level == Level::Error)
    }

    /// Tells whether `later`, a trial started after `self`, starts with no refusal recorded
    /// since `self` but an error's.
    pub fn only_errs_before(&self, later: &Trial) -> bool {
        let error = later.refusals.recorded.as_ref().is_some_and(|r| r.is_error());
        self.refusals == later.refusals || error && self.refusals.same_checked_first(&later.refusals)
    }

    /// Undoes the trial's diagnostics, but those completions reported, and its refusal.
    pub fn rollback(self, t: &mut Typer<'_>) {
        t.retract_diags(self.diags);
        t.restore_refusals(self.refusals);
    }

    /// Undoes the trial's refusal and the errors reported for refusals, keeping the one recorded
    /// as the refusal an undone implicit attempt met, and its other diagnostics.
    pub fn rollback_attempt(self, t: &mut Typer<'_>) {
        t.retract_refusal_errors(self.diags);
        t.restore_unsupported(self.refusals);
    }

    /// The number of diagnostics before the trial.
    pub fn diags(&self) -> usize {
        self.diags
    }
}
