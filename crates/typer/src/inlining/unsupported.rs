use crate::typer::Refusal;
use syntax::ast::Span;

/// The refusal of an expansion dotty reports several errors of.
pub const SECOND_ERROR: Refusal = Refusal::dotty_error("a second error in one inline expansion");

/// Where and why a unit's inlining is outside the subset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsupported {
    pub at: Span,
    pub refusal: Refusal,
}

impl From<(Span, Refusal)> for Unsupported {
    fn from((at, refusal): (Span, Refusal)) -> Self {
        Unsupported { at, refusal }
    }
}

/// Wraps the text of a function that returns no `Refusal` yet, with the kind `Refusal::from` gives it.
impl From<(Span, &'static str)> for Unsupported {
    fn from((at, text): (Span, &'static str)) -> Self {
        Unsupported { at, refusal: text.into() }
    }
}
