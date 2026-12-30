//! The errors of the code of `scala.compiletime.testing.typeChecks` as `typeCheckErrors` lists
//! them.

use super::CheckedErrors;
use std::rc::Rc;
use syntax::ast::Span;
use syntax::diag::{Diagnostic, Level};

/// The path of the source of the code of `typeChecks` (dotty's `SourceFile.virtual`).
pub const CHECKED_SOURCE: &str = "tasty-reflect";

/// The call of `typeChecks` whose code is typed and expanded.
#[derive(Clone, Default, Debug)]
pub struct CheckedCall {
    /// The outermost inline call around it, if it is in an expansion.
    pub within: Option<Span>,
    /// The outermost inline call in a file of the unit around it, outside every other
    /// `typeChecks`, or itself.
    pub calling: Option<Span>,
    /// Its code, which the spans in another source of a macro call in it are in; none if
    /// `is_nested`, as they may be in the outer code as well.
    pub code: Option<Rc<str>>,
    /// Whether it is in the code of another `typeChecks`.
    pub is_nested: bool,
}

/// What reported an error of the code of `typeChecks` (`scala.compiletime.testing.ErrorKind`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ErrorKind {
    Parser,
    Typer,
}

/// An error of the code of `typeChecks`: its span in the code, message and kind.
#[derive(Clone, Debug)]
pub struct CodeError {
    pub at: Span,
    pub message: String,
    pub kind: ErrorKind,
}

/// Converts the errors among `diags` to errors of kind `kind` of the code of `typeChecks`, a
/// parser's at offsets of the code, the typer's in another source or, of a macro, at `call`, the
/// call of `typeChecks` in the file, or its start; `None` if one is elsewhere. Their messages have
/// no colors.
pub fn code_errors(diags: &[Diagnostic], kind: ErrorKind, call: Option<Span>) -> CheckedErrors {
    let errors = diags.iter().filter(|d| d.level == Level::Error);
    errors
        .map(|d| {
            let at = Span::new(d.start, d.end, d.offset?);
            let at = if kind == ErrorKind::Parser { at.in_other_source() } else { at };
            let at_call = call.is_some_and(|c| at == c || (at.start(), at.end()) == (c.start(), c.start()));
            let listed = at.is_in_other_source() || at_call;
            listed.then(|| CodeError { at, message: without_colors(&d.message), kind })
        })
        .collect()
}

/// Removes the ANSI color sequences `ESC [ … m` from `message` (dotty's `Diagnostic.message`).
fn without_colors(message: &str) -> String {
    let mut parts = message.split("\u{1b}[");
    let mut kept = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        match part.trim_start_matches(|c: char| c == ';' || c.is_ascii_digit()).strip_prefix('m') {
            Some(rest) => kept.push_str(rest),
            None => kept.extend(["\u{1b}[", part]),
        }
    }
    kept
}
