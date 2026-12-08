use crate::{Result, Unsupported};
use std::panic::{AssertUnwindSafe, catch_unwind};
use syntax::ast::Span;

/// Runs `generate`, the generation of `what` at `at`, and refuses it where it panics, the panic's
/// message in the refusal.
pub fn refusing_panics<T>(at: Span, what: &str, generate: impl FnOnce() -> Result<T>) -> Result<T> {
    catch_unwind(AssertUnwindSafe(generate)).unwrap_or_else(|panic| {
        let message = match (panic.downcast_ref::<&str>(), panic.downcast_ref::<String>()) {
            (Some(text), _) => text,
            (_, Some(text)) => text.as_str(),
            _ => "no message",
        };
        Err(Unsupported::new(at, format!("{what}, whose generation panicked: {message}")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_is_refused_with_its_message_and_position() {
        let at = Span::new(3, 5, 3);
        let refused = refusing_panics::<()>(at, "this class", || panic!("index {} out of bounds", 7));
        let Err(Unsupported { at: refused_at, what, .. }) = refused else { panic!("not refused") };
        assert_eq!(refused_at, at);
        assert_eq!(what, "this class, whose generation panicked: index 7 out of bounds");
    }

    #[test]
    fn an_outcome_without_panic_is_kept() {
        assert_eq!(refusing_panics(Span::NONE, "this unit", || Ok(1)).ok(), Some(1));
    }
}
