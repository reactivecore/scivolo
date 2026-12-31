// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TyperState.scala
//   compiler/src/dotty/tools/dotc/core/Contexts.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The typer's state before a trial, to which an abandoned trial takes the typer back.

use super::{RefusalMark, Typer, implicits::Snapshot, trial::Trial};
use crate::constraint::attempt::{Attempt, SetAside};
use syntax::diag::{Diagnostic, Level};
use tasty::{GadtChanges, Mark};

/// The typer's state before a trial (dotty's `TyperState`): the reports, the constraint, the GADT
/// constraint and the dictionary of by-name implicits. A trial ends with `commit` or one of the
/// `abandon` methods; none takes back the fresh names made, which dotty keeps in the compilation
/// unit (`Typer::name_mark`).
#[must_use]
#[derive(Clone)]
pub struct TyperMark {
    pub reports: Trial,
    pub constraint: Attempt,
    gadt: Mark,
    pub dictionary: Snapshot,
}

/// The changes of a successful trial of an implicit search, undone while others are tried
/// (dotty's `SearchSuccess.tstate`).
pub struct Parked {
    constraint: SetAside,
    gadt: Option<GadtChanges>,
    diags: Vec<Diagnostic>,
    /// The refusal or error it recorded, if any.
    refusals: Option<RefusalMark>,
}

impl Parked {
    /// Makes the changes of the trial again, in the state it started from (dotty's
    /// `tstate.commit`).
    pub fn resume(self, t: &mut Typer<'_>) {
        t.constraint.resume(self.constraint);
        if let Some(gadt) = self.gadt {
            t.u.gadt_mut().redo(gadt);
        }
        t.diags.items.extend(self.diags);
        if let Some(refusals) = self.refusals {
            t.restore_refusals(refusals);
        }
    }
}

/// What a trial undone with its diagnostics gave (`Typer::explored`).
pub struct Explored<T> {
    pub result: T,
    /// Whether it recorded no refusal.
    pub clean: bool,
    /// The diagnostics it reported, but the errors of refusals.
    pub diags: Vec<Diagnostic>,
}

impl<T> Explored<T> {
    /// Tells whether the trial reported an error that is no refusal's.
    pub fn erred(&self) -> bool {
        self.diags.iter().any(|d| d.level == Level::Error)
    }
}

impl TyperMark {
    /// Starts a trial.
    pub fn trial(t: &Typer<'_>) -> Self {
        TyperMark {
            reports: Trial::start(t),
            constraint: t.constraint.attempt(),
            gadt: t.u.gadt().mark(),
            dictionary: t.history.snapshot(),
        }
    }

    /// Ends the trial and keeps its changes, which a trial around it may still undo (dotty's
    /// `TyperState.commit`).
    pub fn commit(self) {}

    /// Ends the trial and undoes its changes, the diagnostics and refusals completions reported
    /// kept (dotty's failed `tryEither`).
    pub fn abandon(self, t: &mut Typer<'_>) {
        t.retract_diags(self.reports.diags());
        self.abandon_but_diags(t);
    }

    /// Ends the trial of an implicit search and undoes its changes but the diagnostics that are no
    /// refusal's error, which the search's caller keeps or drops.
    pub fn abandon_search(self, t: &mut Typer<'_>) {
        t.retract_refusal_errors(self.reports.diags());
        self.abandon_but_diags(t);
    }

    /// Ends a trial and undoes its changes, for `Parked::resume`; the diagnostics completions
    /// reported stay.
    pub fn park(self, t: &mut Typer<'_>) -> Parked {
        let diags = t.take_diags(self.reports.diags());
        let gadt = t.u.gadt().changes_since(self.gadt);
        t.u.gadt_mut().rollback(self.gadt);
        let constraint = t.constraint.set_aside(self.constraint);
        let refusals = self.reports.recorded(t).then(|| t.refusal_mark());
        if refusals.is_some() {
            t.restore_refusals(self.reports.refusals);
        }
        Parked { constraint, gadt, diags, refusals }
    }

    /// Undoes the trial's changes but the diagnostics, keeping its refusal as the one an undone
    /// trial met, which the refusal of a candidate names.
    fn abandon_but_diags(self, t: &mut Typer<'_>) {
        let before = &self.reports.refusals;
        if t.unsupported != before.recorded
            && let Some(r) = t.unsupported.take()
        {
            t.undone_unsupported = Some(r);
        }
        t.restore_refusals(before.clone());
        self.abandon_but_reports(t);
    }

    /// Ends the trial and undoes its changes but the diagnostics and the refusal.
    pub fn abandon_but_reports(self, t: &mut Typer<'_>) {
        t.constraint.abandon(self.constraint);
        t.u.gadt_mut().rollback(self.gadt);
        t.history.restore(self.dictionary);
    }
}

impl Typer<'_> {
    /// Runs `f` as a trial: commits it if it gives a result and reports neither an error nor a
    /// refusal, else abandons it and gives `None` (dotty's `tryEither`).
    pub fn tried<T>(&mut self, f: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let before = TyperMark::trial(self);
        let result = f(self).filter(|_| !before.reports.failed(self));
        match result {
            Some(_) => before.commit(),
            None => before.abandon(self),
        }
        result
    }

    /// Runs `f` as a trial and abandons it (dotty's `explore`).
    pub fn explored<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> Explored<T> {
        let reported = self.diags.items.len();
        let (result, clean) = self.speculatively(f);
        let diags = self.diags.items.get(reported..).unwrap_or_default().to_vec();
        self.retract_diags(reported);
        Explored { result, clean, diags }
    }
}
