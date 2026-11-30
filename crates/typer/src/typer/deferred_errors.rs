//! The errors of dotty's `PostTyper` and `RefChecks` noted while typing; dotty runs a phase only
//! if no error was reported before it.

use super::Typer;
use syntax::ast::Span;
use syntax::diag::{Level, Message};

/// How many `PostTyper` and `RefChecks` errors were noted at some point.
#[derive(Clone, Copy)]
pub struct DeferredMarks {
    post_typer: usize,
    ref_checks: usize,
}

impl Typer<'_> {
    /// Notes `PostTyper` error `msg` at `at`, as for `new T` of a trait `T`.
    pub fn post_typer_error(&mut self, at: Span, msg: Message) {
        self.post_typer_errors.push((at, msg));
    }

    /// Reports the errors of dotty's `PostTyper` noted so far if the first `typed` diagnostics,
    /// those of typing, hold no error.
    pub fn report_post_typer_errors(&mut self, typed: usize) {
        let noted = std::mem::take(&mut self.post_typer_errors);
        if !self.diags.items[..typed].iter().any(|d| d.level == Level::Error) {
            noted.into_iter().for_each(|(at, msg)| self.error_at(at, msg));
        }
    }

    /// Reports the errors of dotty's `RefChecks` noted while typing, if no error was reported
    /// before them.
    pub fn report_refchecks_errors(&mut self) {
        let noted = std::mem::take(&mut self.refchecks_errors);
        self.report_if_no_errors(noted, 0);
    }

    /// Counts the `PostTyper` and `RefChecks` errors noted so far.
    pub fn deferred_marks(&self) -> DeferredMarks {
        DeferredMarks { post_typer: self.post_typer_errors.len(), ref_checks: self.refchecks_errors.len() }
    }

    /// Takes the `PostTyper` and `RefChecks` errors noted since `noted` and reports each phase's
    /// if no error was reported from diagnostic `reported` on, as after typing the code of
    /// `typeChecks`.
    pub fn report_deferred_errors_since(&mut self, noted: DeferredMarks, reported: usize) {
        let post_typer: Vec<_> = self.post_typer_errors.drain(noted.post_typer..).collect();
        let ref_checks: Vec<_> = self.refchecks_errors.drain(noted.ref_checks..).collect();
        self.report_if_no_errors(post_typer, reported);
        self.report_if_no_errors(ref_checks, reported);
    }

    /// Reports `noted` if no error was reported from diagnostic `reported` on.
    fn report_if_no_errors(&mut self, noted: Vec<(Span, Message)>, reported: usize) {
        if self.diags.items[reported..].iter().any(|d| d.level == Level::Error) {
            return;
        }
        for (at, msg) in noted {
            self.error_at(at, msg);
        }
    }
}
