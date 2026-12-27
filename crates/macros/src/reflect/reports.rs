// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The errors and warnings of `quotes.reflect.report`, recorded with their spans.

use super::Fallible;
use super::positions::At;
use crate::host::Host;
use syntax::ast::Span;
use syntax::diag::Level;
use typer::tpd::TNodeId;

impl Host {
    /// Reports `message` at `at`, at the expansion for none; without a position as `error_at`.
    pub fn error(&mut self, at: Option<TNodeId>, message: String) {
        let unlisted = self.typer.in_checked_code && at.is_some_and(|t| self.is_of_library(t));
        let span = if unlisted { Span::NONE } else { self.report_span(at) };
        self.reported.push((Level::Error, span, message));
    }

    /// Reports `message` at `at`, which the typer moves to the inline call if it is in a library's
    /// source; without a position, which `typeCheckErrors` refuses, for a library's in checked code.
    pub fn error_at(&mut self, at: At, message: String) -> Fallible<()> {
        let unlisted = self.typer.in_checked_code && self.source(at.file).is_err();
        let span = self.span_of(at)?;
        let span = if unlisted { Span::NONE } else { span };
        self.reported.push((Level::Error, span, message));
        Ok(())
    }

    /// Warns `message` at `at`, at the expansion for none.
    pub fn warning(&mut self, at: Option<TNodeId>, message: String) {
        let span = self.report_span(at);
        self.reported.push((Level::Warning, span, message));
    }

    /// Warns `message` at `at`, as `error_at` reports an error.
    pub fn warning_at(&mut self, at: At, message: String) -> Fallible<()> {
        let span = self.span_of(at)?;
        self.reported.push((Level::Warning, span, message));
        Ok(())
    }

    fn report_span(&self, at: Option<TNodeId>) -> Span {
        match at {
            Some(t) => self.tpd.span(t).without_inlined_call(),
            None => self.expansion,
        }
    }
}
