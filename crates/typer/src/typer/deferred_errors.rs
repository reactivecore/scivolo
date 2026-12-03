//! The errors of dotty's `PostTyper` and `RefChecks` noted while typing; dotty runs a phase only
//! if no error was reported before it.

use super::Typer;
use crate::tpd::TNodeId;
use syntax::ast::Span;
use syntax::diag::{Level, Message};

/// How many `PostTyper` and `RefChecks` errors and pending `val` parameter checks were noted at
/// some point.
#[derive(Clone, Copy)]
pub struct DeferredMarks {
    post_typer: usize,
    ref_checks: usize,
    val_params: usize,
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

    /// Counts the `PostTyper` and `RefChecks` errors and the pending `val` parameter checks noted
    /// so far.
    pub fn deferred_marks(&self) -> DeferredMarks {
        DeferredMarks {
            post_typer: self.post_typer_errors.len(),
            ref_checks: self.refchecks_errors.len(),
            val_params: self.val_param_checks.len(),
        }
    }

    /// Runs the `PostTyper` checks on `typed`, the code of `typeChecks`, if no error was reported
    /// from diagnostic `reported` on: its variances, applied types and `PolyFunction` types, and
    /// the errors noted since `noted`; then reports the `RefChecks` errors noted since `noted`,
    /// those of its `val` parameter checks included, if none was reported.
    pub fn report_deferred_errors_since(&mut self, typed: TNodeId, noted: DeferredMarks, reported: usize) {
        self.check_val_parameter_overrides(noted.val_params);
        let post_typer: Vec<_> = self.post_typer_errors.drain(noted.post_typer..).collect();
        let ref_checks: Vec<_> = self.refchecks_errors.drain(noted.ref_checks..).collect();
        if self.diags.items[reported..].iter().any(|d| d.level == Level::Error) {
            return;
        }
        self.check_variances(typed);
        self.check_applied_types(typed);
        self.check_poly_function_types(typed);
        for (at, msg) in post_typer {
            self.error_at(at, msg);
        }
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
