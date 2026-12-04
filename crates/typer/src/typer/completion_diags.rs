// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! Diagnostics and refusals of completions, reported even when the typing that triggered them is
//! retracted (dotty's `Completer` reporting in its creation context).

use super::Typer;
use syntax::ast::Span;
use syntax::diag::Diagnostic;

/// The reports before a completion: the number of diagnostics and the refusal set aside.
pub struct CompletionMark {
    diags: usize,
    refusal: Option<(Span, String)>,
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
        self.completion_diags.extend(reported.iter().cloned());
        let refusal = std::mem::replace(&mut self.unsupported, mark.refusal);
        self.completion_refusals.extend(refusal);
    }

    /// Drops the diagnostics from `mark` on but those completions reported.
    pub fn retract_diags(&mut self, mark: usize) {
        let dropped = self.diags.items.split_off(mark.min(self.diags.items.len()));
        let kept = dropped.into_iter().filter(|d| self.completion_diags.iter().any(|c| same(c, d)));
        self.diags.items.extend(kept);
    }

    /// Drops the diagnostics from `from` up to `to` as `retract_diags` drops those from a mark.
    pub fn retract_diags_between(&mut self, (from, to): (usize, usize)) {
        let rest = self.diags.items.split_off(to.min(self.diags.items.len()));
        self.retract_diags(from);
        self.diags.items.extend(rest);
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

    /// Takes the refusals recorded: those of completions, then the first one since.
    pub fn take_refusals(&mut self) -> Vec<(Span, String)> {
        let mut refusals = std::mem::take(&mut self.completion_refusals);
        refusals.extend(self.unsupported.take());
        refusals
    }
}

fn same(a: &Diagnostic, b: &Diagnostic) -> bool {
    (a.level, a.start, a.end, a.offset, &a.message) == (b.level, b.start, b.end, b.offset, &b.message)
}
