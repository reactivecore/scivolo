//! The errors dotty reports for refusals of programs it rejects, and their reporting where such a
//! refusal ends typing.

use super::{Recorded, Typer};
use syntax::ast::Span;
use syntax::diag::ErrorMessageId::{self, *};
use syntax::diag::{Message, MessageId};

/// The error dotty reports where a refusal of a program it rejects ends typing: its id and a
/// plain text that says the same as dotty's message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DottyError {
    pub id: MessageId,
    pub text: &'static str,
}

impl DottyError {
    const fn new(code: ErrorMessageId, kind: &'static str, explained: bool, text: &'static str) -> Self {
        DottyError { id: MessageId { code, kind, explained }, text }
    }

    /// Makes the message dotty's reporter shows for the error.
    pub fn message(self) -> Message {
        Message { text: self.text.to_owned(), id: Some(self.id) }
    }

    /// Determines where dotty reports the error of a refusal at `at`: a missing implicit argument
    /// at the end of the tree that takes it (dotty's `issueErrors`), another error at `at`.
    pub fn position(self, at: Span) -> Span {
        match self.id.code {
            MissingImplicitArgument => at.end_pos(),
            _ => at,
        }
    }
}

/// dotty's `TypeMismatch`.
pub const TYPE_MISMATCH: DottyError =
    DottyError::new(TypeMismatch, "Type Mismatch", true, "Found type does not conform to the required type");
/// dotty's `MissingArgument`.
pub const MISSING_ARGUMENT: DottyError =
    DottyError::new(MissingArgument, "Type", false, "missing argument for a parameter of the method");
/// dotty's `MethodDoesNotTakeParameters`.
pub const NO_PARAMETERS: DottyError =
    DottyError::new(MethodDoesNotTakeParameters, "Type", true, "the applied value does not take parameters");
/// dotty's `NoMatchingOverload`.
pub const NO_MATCHING_OVERLOAD: DottyError = DottyError::new(
    NoMatchingOverload,
    "Type",
    false,
    "None of the overloaded alternatives match the arguments",
);
/// dotty's `NoMatchingOverload` for a reference that is not applied.
pub const NO_EXPECTED_OVERLOAD: DottyError = DottyError::new(
    NoMatchingOverload,
    "Type",
    false,
    "None of the overloaded alternatives match the expected type",
);
/// dotty's `OnlyFunctionsCanBeFollowedByUnderscore`.
pub const UNDERSCORE_AFTER_VALUE: DottyError = DottyError::new(
    OnlyFunctionsCanBeFollowedByUnderscore,
    "Syntax",
    true,
    "Only function types can be followed by _",
);
/// dotty's `AmbiguousReference`.
pub const AMBIGUOUS_NAME: DottyError = DottyError::new(
    AmbiguousReference,
    "Reference",
    true,
    "Reference is ambiguous: defined in an enclosing scope and imported in an inner one",
);
/// dotty's `AmbiguousOverload`.
pub const AMBIGUOUS_OVERLOAD: DottyError = DottyError::new(
    AmbiguousOverload,
    "Reference",
    true,
    "Ambiguous overload: more than one alternative matches the arguments",
);
/// dotty's `MissingImplicitArgument` for no candidate.
pub const MISSING_GIVEN: DottyError = DottyError::new(
    MissingImplicitArgument,
    "Type",
    false,
    "No given instance of the required type was found",
);
/// dotty's `MissingImplicitArgument` for ambiguous candidates.
pub const AMBIGUOUS_GIVEN: DottyError = DottyError::new(
    MissingImplicitArgument,
    "Type",
    false,
    "No best given instance of the required type was found: the candidates are ambiguous",
);
/// dotty's `DoesNotConformToBound`.
pub const OUTSIDE_BOUND: DottyError = DottyError::new(
    DoesNotConformToBound,
    "Type Mismatch",
    true,
    "Type argument does not conform to its bound",
);

impl Typer<'_> {
    /// Drops the diagnostics from `mark` on that report the error of a refusal.
    pub fn retract_refusal_errors(&mut self, mark: usize) {
        let since = self.diags.items.split_off(mark.min(self.diags.items.len()));
        self.diags.items.extend(since.into_iter().filter(|d| !d.for_refusal));
    }

    /// Reports `error`, which dotty reports for a refusal at `at`, if `at` lies in the unit.
    pub fn report_dotty_error(&mut self, at: Span, error: DottyError) {
        if at.exists() && !at.is_in_other_source() {
            self.error_at(error.position(at), error.message());
            if let Some(d) = self.diags.items.last_mut() {
                d.for_refusal = true;
            }
        }
    }

    /// Reports each of the first `before` refusals of `refused`, those recorded before the inline
    /// calls expand, that lies in the unit and stands for a dotty error as that error, as for
    /// `val n: Int = "a"`, unless it is reported already, and removes it from `refused`.
    pub fn report_refusal_errors(&mut self, refused: &mut Vec<Recorded>, before: usize) {
        let mut index = 0;
        refused.retain(|r| {
            index += 1;
            match r.error {
                Some(error) if index <= before && r.at.exists() && !r.at.is_in_other_source() => {
                    if self.reported_at(r.at, error).is_none() {
                        self.report_dotty_error(r.at, error);
                    }
                    false
                }
                _ => true,
            }
        });
    }

    /// Finds the diagnostic of `error` reported for a refusal at `at`, the last one.
    fn reported_at(&self, at: Span, error: DottyError) -> Option<usize> {
        let at = error.position(at);
        self.diags.items.iter().rposition(|d| {
            d.for_refusal
                && d.offset == Some(at.point())
                && (d.start, d.end) == (at.start(), at.end())
                && d.message == error.text
        })
    }

    /// Runs `f`, the typing of an attempt whose failure dotty reports as another error: the
    /// record of an error `f` makes first stays a refusal, its error not reported.
    pub fn refusing_only<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let refused = self.unsupported.is_some();
        let result = f(self);
        let Some(r) = self.unsupported.as_mut().filter(|_| !refused) else { return result };
        if let Some(error) = r.error.take().filter(|_| r.is_error()) {
            let at = r.at;
            if let Some(i) = self.reported_at(at, error) {
                self.diags.items.remove(i);
            }
        }
        result
    }
}
