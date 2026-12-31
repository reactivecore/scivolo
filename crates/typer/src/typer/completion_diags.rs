// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! Diagnostics and refusals of completions, reported even when the typing that triggered them is
//! retracted (dotty's `Completer` reporting in its creation context).

use super::{Recorded, Typer};
use crate::tpd::TNodeId;
use syntax::ast::Span;
use syntax::diag::{Diagnostic, Level};

/// The reports before a completion: the number of diagnostics and the refusal set aside.
pub struct CompletionMark {
    diags: usize,
    refusal: Option<Recorded>,
}

impl Typer<'_> {
    /// Starts a completion's reports: sets the refusal recorded so far aside.
    pub fn start_completion_reports(&mut self) -> CompletionMark {
        CompletionMark { diags: self.diags.items.len(), refusal: self.unsupported.take() }
    }

    /// Records the diagnostics and the refusal since `mark` as reported by a completion, and
    /// restores the refusal set aside.
    pub fn record_completion_reports(&mut self, mark: CompletionMark) {
        let reported = self.diags.items.get(mark.diags..).unwrap_or_default();
        self.late.completion_diags.extend(reported.iter().cloned());
        let refusal = std::mem::replace(&mut self.unsupported, mark.refusal);
        self.late.completion_refusals.extend(refusal);
    }

    /// Drops the diagnostics from `mark` on but those completions reported.
    pub fn retract_diags(&mut self, mark: usize) {
        self.take_diags(mark);
    }

    /// Takes the diagnostics from `mark` on but those completions reported.
    pub fn take_diags(&mut self, mark: usize) -> Vec<Diagnostic> {
        let since = self.diags.items.split_off(mark.min(self.diags.items.len()));
        let of_completion = |d: &Diagnostic| self.late.completion_diags.iter().any(|c| same(c, d));
        let (kept, taken): (Vec<_>, Vec<_>) = since.into_iter().partition(of_completion);
        self.diags.items.extend(kept);
        taken
    }

    /// Drops the diagnostics from `mark` on but those completions reported outside the code of
    /// `typeChecks`, whose definitions report to its own reporter.
    pub fn retract_checked_code_diags(&mut self, mark: usize) {
        self.retract_diags(mark);
        let mark = mark.min(self.diags.items.len());
        let kept = self.diags.items.split_off(mark).into_iter();
        let kept = kept.filter(|d| !Span::synthetic(d.start, d.end).is_in_other_source());
        self.diags.items.extend(kept);
    }

    /// Forgets the diagnostics completions recorded since `mark` of definitions in the code of
    /// `typeChecks`, whose positions are those of other trees in the next such code.
    pub fn forget_checked_completion_diags(&mut self, mark: usize) {
        let since = self.late.completion_diags.split_off(mark.min(self.late.completion_diags.len()));
        let kept = since.into_iter().filter(|d| !Span::synthetic(d.start, d.end).is_in_other_source());
        self.late.completion_diags.extend(kept);
    }

    /// Keeps one of each diagnostic from `mark` on that completions reported repeatedly, of a
    /// definition typed again with the argument around it, as `val y = x.foo` in
    /// `w.m({ val y = x.foo; y })`, whose earlier reports dotty drops with the first typing.
    pub fn unrepeat_completion_diags(&mut self, mark: usize) {
        let since = self.diags.items.split_off(mark.min(self.diags.items.len()));
        for d in since {
            let of_completion = self.late.completion_diags.iter().any(|c| same(c, &d));
            if !of_completion || !self.diags.items[mark..].iter().any(|k| same(k, &d)) {
                self.diags.items.push(d);
            }
        }
    }

    /// Determines whether a completion reported an error inside tree `t`.
    pub fn has_completion_error(&self, t: TNodeId) -> bool {
        let span = self.tpd.span(t);
        let inside = |d: &Diagnostic| d.start >= span.start() && d.end <= span.end();
        self.late.completion_diags.iter().any(|d| d.level == Level::Error && inside(d))
    }

    /// Takes back the first refusal completions recorded since `mark` of definitions in the code
    /// of `typeChecks`, whose definitions report to its own reporter, and drops the others of
    /// such definitions; keeps those of definitions elsewhere.
    pub fn checked_completion_refusal(&mut self, mark: usize) -> Option<Recorded> {
        let since = self.late.completion_refusals.split_off(mark.min(self.late.completion_refusals.len()));
        let (checked, elsewhere): (Vec<Recorded>, Vec<Recorded>) =
            since.into_iter().partition(|r| r.at.is_in_other_source());
        self.late.completion_refusals.extend(elsewhere);
        checked.into_iter().next()
    }

    /// Takes the refusals recorded: those of completions, then the first one since.
    pub fn take_refusals(&mut self) -> Vec<Recorded> {
        let refusals = std::mem::take(&mut self.late.completion_refusals);
        refusals.into_iter().chain(self.unsupported.take()).collect()
    }
}

fn same(a: &Diagnostic, b: &Diagnostic) -> bool {
    (a.level, a.start, a.end, a.offset, &a.message) == (b.level, b.start, b.end, b.offset, &b.message)
}
