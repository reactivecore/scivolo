//! Refusals of the typer with their kind; a bare text (`Refusal::from`) is a gap.

use super::Typer;
use super::implicits::{CANDIDATE_OUTSIDE, NESTED_OUTSIDE};
use super::refusal_errors::DottyError;
use syntax::ast::Span;

/// What a refusal says about the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefusalKind {
    /// The program uses a construct outside the supported subset.
    Gap,
    /// Dotty rejects the program too, with an error the typer does not report.
    DottyError,
    /// An implicit candidate does not fit; the search goes on with the next one.
    Misfit,
    /// An error dotty reports too (`report::MISMATCH`), reported where found; its record fails
    /// the trial around it (`Trial`), else reports the error once typing ends.
    Error,
    /// The typer reached a state it does not expect.
    Internal,
    /// A macro needs an implicit search the typer makes; its run is repeated with the answer.
    Search,
    /// A macro call whose implementation the run defines: the build compiles the calling file
    /// after the others (dotty's `CompilationUnit.suspend`).
    Suspended,
}

impl RefusalKind {
    /// Names the kind in snake case, as `--report` writes it (`dotty_error`).
    pub fn name(self) -> &'static str {
        match self {
            RefusalKind::Gap => "gap",
            RefusalKind::DottyError => "dotty_error",
            RefusalKind::Misfit => "misfit",
            RefusalKind::Error => "error",
            RefusalKind::Internal => "internal",
            RefusalKind::Search => "search",
            RefusalKind::Suspended => "suspended",
        }
    }
}

/// A refusal: its text, as the user sees it after `unsupported`, its kind, and the error dotty
/// reports for it if it ends typing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub text: &'static str,
    pub kind: RefusalKind,
    pub error: Option<DottyError>,
}

impl Refusal {
    const fn of(text: &'static str, kind: RefusalKind) -> Self {
        Refusal { text, kind, error: None }
    }

    /// Creates a refusal of a construct outside the subset.
    pub const fn gap(text: &'static str) -> Self {
        Refusal::of(text, RefusalKind::Gap)
    }

    /// Creates a refusal of a program dotty rejects too.
    pub const fn dotty_error(text: &'static str) -> Self {
        Refusal::of(text, RefusalKind::DottyError)
    }

    /// Creates the failure of an implicit candidate that does not fit.
    pub const fn misfit(text: &'static str) -> Self {
        Refusal::of(text, RefusalKind::Misfit)
    }

    /// Creates the refusal of a state the frontend does not expect.
    pub const fn internal(text: &'static str) -> Self {
        Refusal::of(text, RefusalKind::Internal)
    }

    /// Creates the record of an error dotty reports too, failing a call it tries.
    pub const fn error(text: &'static str) -> Self {
        Refusal::of(text, RefusalKind::Error)
    }

    /// Creates the refusal that stops a macro's run for an implicit search the typer makes.
    pub const fn search(text: &'static str) -> Self {
        Refusal::of(text, RefusalKind::Search)
    }

    /// Creates the refusal of a macro call whose implementation the run defines.
    pub const fn suspended(text: &'static str) -> Self {
        Refusal::of(text, RefusalKind::Suspended)
    }

    /// Makes the refusal one reported as dotty's error `error` where it ends typing.
    pub const fn reported_as(self, error: DottyError) -> Self {
        Refusal { error: Some(error), ..self }
    }

    /// Records the refusal at `at`.
    pub fn at(self, at: Span) -> Recorded {
        Recorded { at, text: self.text.to_owned(), kind: self.kind, error: self.error }
    }

    /// Tells whether the refusal only means that an implicit candidate does not fit.
    pub fn is_misfit(self) -> bool {
        self.kind == RefusalKind::Misfit
    }
}

/// Creates the refusal of a construct outside the subset with text `text`.
impl From<&'static str> for Refusal {
    fn from(text: &'static str) -> Self {
        Refusal::gap(text)
    }
}

/// A refusal recorded for the user (`Typer::unsupported`): where, its text, its kind, and the
/// error dotty reports for it if it ends typing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    pub at: Span,
    pub text: String,
    pub kind: RefusalKind,
    pub error: Option<DottyError>,
}

impl Recorded {
    /// Creates the record of a construct outside the subset at `at`, with text `text`.
    pub fn new(at: Span, text: String) -> Self {
        Recorded { at, text, kind: RefusalKind::Gap, error: None }
    }

    /// Records `what` at `at`; for an implicit attempt's refusal, with the refusal `undone` an
    /// undone attempt met: a gap, but suspended if `undone` is.
    pub fn with_undone(at: Span, what: Refusal, undone: Option<Recorded>) -> Self {
        let Some(inner) = undone.filter(|_| what == CANDIDATE_OUTSIDE || what == NESTED_OUTSIDE) else {
            return what.at(at);
        };
        let kind = match inner.kind {
            RefusalKind::Suspended => RefusalKind::Suspended,
            _ => RefusalKind::Gap,
        };
        Recorded { at, text: format!("{}: {}", what.text, inner.text), kind, error: None }
    }

    /// Tells whether the record stands for an error, which fails a call dotty tries.
    pub fn is_error(&self) -> bool {
        self.kind == RefusalKind::Error
    }

    /// Tells whether this is a record of `refusal`.
    pub fn is(&self, refusal: Refusal) -> bool {
        self.kind == refusal.kind && self.text == refusal.text
    }
}

impl Typer<'_> {
    /// Records that the construct at `span` is outside the subset, as `unsupported_at` does: the
    /// refusal `made` makes of the one an undone implicit attempt recorded, unless one is recorded
    /// already. A misfit does not end a completion request (`Typer::probe_unsupported`).
    pub fn record_refusal(&mut self, span: Span, made: impl FnOnce(Option<Recorded>) -> Recorded) {
        self.reports += 1;
        if let Some((_, first)) = &mut self.checked_code {
            let at = if span.exists() { 0 } else { self.diags.items.len() };
            *first = Some(first.map_or(at, |f| f.min(at)));
        }
        if self.unsupported.is_none() {
            let refusal = made(self.undone_unsupported.take());
            if refusal.kind != RefusalKind::Misfit {
                self.probe_unsupported();
            }
            self.unsupported = Some(refusal);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::implicits::AMBIGUOUS;
    use super::*;
    use crate::inlining::SUSPENDED;

    /// An implicit attempt's refusal wrapping a suspended macro call's is suspended, else a gap;
    /// another refusal keeps its kind.
    #[test]
    fn wrapped_refusals() {
        let undone = |r: Refusal| Some(r.at(Span::NONE));
        let suspended = Recorded::with_undone(Span::NONE, CANDIDATE_OUTSIDE, undone(SUSPENDED));
        assert_eq!(suspended.text, format!("{}: {}", CANDIDATE_OUTSIDE.text, SUSPENDED.text));
        assert_eq!(suspended.kind, RefusalKind::Suspended);
        let trial = Recorded::with_undone(Span::NONE, NESTED_OUTSIDE, undone(Refusal::error("x")));
        assert_eq!(trial.kind, RefusalKind::Gap);
        let other = Recorded::with_undone(Span::NONE, "a construct".into(), undone(SUSPENDED));
        assert_eq!((other.text.as_str(), other.kind), ("a construct", RefusalKind::Gap));
        let ambiguous = Recorded::with_undone(Span::NONE, AMBIGUOUS, undone(SUSPENDED));
        assert_eq!(ambiguous.kind, RefusalKind::DottyError);
    }
}
