// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TyperState.scala

use super::super::{Typer, implicits::Snapshot, trial::Trial, unique_names::UniqueMark};
use crate::constraint::attempt::Attempt;
use syntax::names::FreshCounters;

/// The parts of the typer's state that typing a call changes and a failed call restores.
#[derive(Clone)]
pub struct TyperMark {
    pub reports: Trial,
    pub constraint: Attempt,
    pub dictionary: Snapshot,
    pub uniques: UniqueMark,
    pub counters: FreshCounters,
}

impl TyperMark {
    /// Records the typer's current state.
    pub fn take(t: &Typer<'_>) -> Self {
        TyperMark {
            reports: Trial::start(t),
            constraint: t.constraint.attempt(),
            dictionary: t.history.snapshot(),
            uniques: t.syms.uniques.mark(),
            counters: t.fresh.counters(),
        }
    }

    /// Takes the typer back to the state recorded.
    pub fn restore(self, t: &mut Typer<'_>) {
        t.retract_diags(self.reports.diags());
        self.reports.rollback_attempt(t);
        t.constraint.abandon(self.constraint);
        t.history.restore(self.dictionary);
        t.syms.uniques.rollback(self.uniques);
        t.fresh.reset_counters(self.counters);
    }

    /// Tells whether nothing was reported or refused between `before` and `self`.
    pub fn reports_nothing_since(&self, before: &TyperMark) -> bool {
        self.reports == before.reports
    }

    /// Tells whether constraints changed between `before` and `self`.
    pub fn constrained_since(&self, before: &TyperMark) -> bool {
        self.constraint != before.constraint
    }

    /// Tells whether nothing a trial undoes changed between `earlier` and `self` but constraints,
    /// diagnostics after those of `earlier`, and the record of an error.
    pub fn fails_only_since(&self, earlier: &TyperMark) -> bool {
        let rest = TyperMark { reports: earlier.reports.clone(), ..self.clone() };
        self.reports.diags() >= earlier.reports.diags()
            && earlier.reports.only_errs_before(&self.reports)
            && rest.is_same_but_constraint(earlier)
    }

    /// Tells whether an adaptation failed between `earlier` and `self` and changed nothing else
    /// a trial undoes but constraints: it reported an error or recorded one.
    pub fn failed_since(&self, earlier: &TyperMark, t: &Typer<'_>) -> bool {
        earlier.reports.failed_before(&self.reports, t) && self.fails_only_since(earlier)
    }

    /// Tells whether nothing a trial undoes but constraints changed between `self` and `other`.
    pub fn is_same_but_constraint(&self, other: &TyperMark) -> bool {
        let lazies = |m: &TyperMark| -> Vec<_> {
            m.dictionary.0.iter().map(|l| (l.tpe, l.number, l.rhs, l.refs.len())).collect()
        };
        self.reports == other.reports
            && self.dictionary.1 == other.dictionary.1
            && lazies(self) == lazies(other)
            && self.uniques == other.uniques
            && self.counters.is_copy_of(&other.counters)
    }
}
