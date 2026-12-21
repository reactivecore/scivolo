//! The errors of the code of `scala.compiletime.testing.typeChecks` as `typeCheckErrors` lists
//! them.

use super::CheckedErrors;
use syntax::ast::Span;
use syntax::diag::{Diagnostic, Level};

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
/// call of `typeChecks` in the file; `None` if one is elsewhere.
pub fn code_errors(diags: &[Diagnostic], kind: ErrorKind, call: Option<Span>) -> CheckedErrors {
    let errors = diags.iter().filter(|d| d.level == Level::Error);
    errors
        .map(|d| {
            let at = Span::new(d.start, d.end, d.offset?);
            let at = if kind == ErrorKind::Parser { at.in_other_source() } else { at };
            let listed = at.is_in_other_source() || call == Some(at);
            listed.then(|| CodeError { at, message: d.message.clone(), kind })
        })
        .collect()
}
