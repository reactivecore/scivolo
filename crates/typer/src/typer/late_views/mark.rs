// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TyperState.scala

use super::super::{Typer, implicits::Snapshot, report::RefusalMark, unique_names::UniqueMark};
use crate::constraint::attempt::Attempt;
use syntax::names::FreshCounters;

/// The parts of the typer's state that typing a call changes and a failed call restores.
#[derive(Clone)]
pub struct TyperMark {
    pub diags: usize,
    pub unsupported: RefusalMark,
    pub constraint: Attempt,
    pub dictionary: Snapshot,
    pub uniques: UniqueMark,
    pub counters: FreshCounters,
}

impl TyperMark {
    /// Records the typer's current state.
    pub fn take(t: &Typer<'_>) -> Self {
        TyperMark {
            diags: t.diags.items.len(),
            unsupported: t.refusal_mark(),
            constraint: t.constraint.attempt(),
            dictionary: t.history.snapshot(),
            uniques: t.syms.uniques.mark(),
            counters: t.fresh.counters(),
        }
    }

    /// Takes the typer back to the state recorded.
    pub fn restore(self, t: &mut Typer<'_>) {
        t.retract_diags(self.diags);
        t.constraint.abandon(self.constraint);
        t.restore_unsupported(self.unsupported);
        t.history.restore(self.dictionary);
        t.syms.uniques.rollback(self.uniques);
        t.fresh.reset_counters(self.counters);
    }

    /// Tells whether nothing was reported or refused between `before` and `self`.
    pub fn reports_nothing_since(&self, before: &TyperMark) -> bool {
        self.diags == before.diags && self.unsupported == before.unsupported
    }

    /// Tells whether constraints changed between `before` and `self`.
    pub fn constrained_since(&self, before: &TyperMark) -> bool {
        self.constraint != before.constraint
    }

    /// Tells whether nothing a trial undoes changed between `earlier` and `self` but constraints,
    /// diagnostics after those of `earlier`, and the refusal by a failure of a call tried.
    pub fn fails_only_since(&self, earlier: &TyperMark) -> bool {
        let unsupported = self.unsupported.fails_only_since(&earlier.unsupported);
        let rest =
            TyperMark { diags: earlier.diags, unsupported: earlier.unsupported.clone(), ..self.clone() };
        self.diags >= earlier.diags && unsupported && rest.is_same_but_constraint(earlier)
    }

    /// Gives the range of the diagnostics reported between `self` and `later`, if any.
    pub fn diags_until(&self, later: &TyperMark) -> Option<(usize, usize)> {
        (later.diags > self.diags).then_some((self.diags, later.diags))
    }

    /// Tells whether nothing a trial undoes but constraints changed between `self` and `other`.
    pub fn is_same_but_constraint(&self, other: &TyperMark) -> bool {
        let lazies = |m: &TyperMark| -> Vec<_> {
            m.dictionary.0.iter().map(|l| (l.tpe, l.number, l.rhs, l.refs.len())).collect()
        };
        self.diags == other.diags
            && self.unsupported == other.unsupported
            && self.dictionary.1 == other.dictionary.1
            && lazies(self) == lazies(other)
            && self.uniques == other.uniques
            && self.counters.is_copy_of(&other.counters)
    }
}
