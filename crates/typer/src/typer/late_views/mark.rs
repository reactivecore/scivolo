use super::super::{Typer, state::TyperMark, unique_names::NameMark};

/// The typer's state and the fresh names made before a call is typed, which a failed call
/// restores.
#[derive(Clone)]
pub struct CallMark {
    pub state: TyperMark,
    names: NameMark,
}

impl CallMark {
    /// Records the typer's current state.
    pub fn take(t: &Typer<'_>) -> Self {
        CallMark { state: TyperMark::trial(t), names: t.name_mark() }
    }

    /// Takes the typer back to the state recorded.
    pub fn restore(self, t: &mut Typer<'_>) {
        self.state.abandon(t);
        t.restore_names(self.names);
    }

    /// Tells whether nothing was reported or refused between `before` and `self`.
    pub fn reports_nothing_since(&self, before: &CallMark) -> bool {
        self.state.reports == before.state.reports
    }

    /// Tells whether nothing but warnings was reported between `before` and `self`, as for the
    /// trailing ` _` of `f _`.
    pub fn only_warns_since(&self, before: &CallMark, t: &Typer<'_>) -> bool {
        !before.state.reports.failed_before(&self.state.reports, t)
    }

    /// Tells whether constraints changed between `before` and `self`.
    pub fn constrained_since(&self, before: &CallMark) -> bool {
        self.state.constraint != before.state.constraint
    }

    /// Tells whether nothing a trial undoes changed between `earlier` and `self` but constraints,
    /// diagnostics after those of `earlier`, and the record of an error.
    pub fn fails_only_since(&self, earlier: &CallMark) -> bool {
        let (now, before) = (&self.state.reports, &earlier.state.reports);
        now.diags() >= before.diags() && before.only_errs_before(now) && self.same_definitions(earlier)
    }

    /// Tells whether an adaptation failed between `earlier` and `self` and changed nothing else
    /// a trial undoes but constraints: it reported an error or recorded one.
    pub fn failed_since(&self, earlier: &CallMark, t: &Typer<'_>) -> bool {
        earlier.state.reports.failed_before(&self.state.reports, t) && self.fails_only_since(earlier)
    }

    /// Tells whether nothing a trial undoes but constraints changed between `self` and `other`.
    pub fn is_same_but_constraint(&self, other: &CallMark) -> bool {
        self.reports_nothing_since(other) && self.same_definitions(other)
    }

    /// Tells whether `self` and `other` have the same dictionary and fresh names.
    fn same_definitions(&self, other: &CallMark) -> bool {
        let lazies = |m: &CallMark| -> Vec<_> {
            m.state.dictionary.0.iter().map(|l| (l.tpe, l.number, l.rhs, l.refs.len())).collect()
        };
        self.state.dictionary.1 == other.state.dictionary.1
            && lazies(self) == lazies(other)
            && self.names.is_same(&other.names)
    }
}
