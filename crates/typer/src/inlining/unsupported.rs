use crate::typer::Refusal;
use syntax::ast::Span;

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

/// Gives the text of a function that returns no `Refusal` yet its kind (`Refusal::from`).
impl From<(Span, &'static str)> for Unsupported {
    fn from((at, text): (Span, &'static str)) -> Self {
        Unsupported { at, refusal: text.into() }
    }
}
