//! The errors of dotty's `PostTyper` and `RefChecks` noted while typing; dotty runs a phase only
//! if no error was reported before it.

use super::Typer;
use crate::tpd::TNodeId;
use syntax::ast::Span;
use syntax::diag::{Diagnostic, Diagnostics, Level, Message};

/// The errors, diagnostics and refusals noted while typing and reported after it. They are
/// drained in this order: `post_typer`, `refchecks` and `name_clashes` after typing, `erasure`
/// behind the unit's diagnostics, `completion_refusals` before the unit's refusal, then `refusals`.
#[derive(Default)]
pub struct LateReports {
    /// The errors of dotty's `PostTyper`, a `new` of an abstract class, a trait or an abstract
    /// type, reported after typing if it reported none.
    pub post_typer: Vec<NotedError>,
    /// The errors of dotty's `RefChecks`, a class not conforming to a parent's self type or a
    /// member overriding a final one, reported after typing if it reported none.
    pub refchecks: Vec<NotedError>,
    /// The errors of dotty's `ElimErasedValueType`, members of one erased signature that do not
    /// match, reported after those of `RefChecks` if there were none.
    pub name_clashes: Vec<NotedError>,
    /// The warnings and errors dotty reports after the typer, in the pattern matcher and erasure;
    /// those of the pattern matcher marked `Phase::PatternMatcher`.
    pub erasure: Diagnostics,
    /// The errors inline expansions and checks with dotty's messages reported.
    pub expansions: Vec<NotedText>,
    /// The diagnostics completions reported.
    pub completion_diags: Vec<Diagnostic>,
    /// The first construct outside the subset of each completion that met one.
    pub completion_refusals: Vec<super::Recorded>,
    /// If set, the refusals of checks dotty makes in `RefChecks`, which wait for `PrepJSInterop`.
    pub refusals: Option<Vec<NotedText>>,
}

/// An error with dotty's message, noted at `at`.
pub struct NotedError {
    pub at: Span,
    pub msg: Message,
}

/// An error message or a refusal, noted at `at`.
#[derive(Clone)]
pub struct NotedText {
    pub at: Span,
    pub text: String,
}

/// How many errors of the phases after typing, pending `val` parameter checks and pending checks of
/// context function results were noted at some point.
#[derive(Clone, Copy)]
pub struct DeferredMarks {
    post_typer: usize,
    ref_checks: usize,
    name_clashes: usize,
    val_params: usize,
    context_results: usize,
}

impl Typer<'_> {
    /// Notes `PostTyper` error `msg` at `at`, as for `new T` of a trait `T`.
    pub fn post_typer_error(&mut self, at: Span, msg: Message) {
        self.late.post_typer.push(NotedError { at, msg });
    }

    /// Notes `RefChecks` error `msg` at `at`, as for a member overriding a final one.
    pub fn refchecks_error(&mut self, at: Span, msg: impl Into<Message>) {
        self.late.refchecks.push(NotedError { at, msg: msg.into() });
    }

    /// Notes `ElimErasedValueType` error `msg` at `at`, as for a method named `f` by its
    /// `@targetName` in a subclass of a class with a like method `f`.
    pub fn name_clash_error(&mut self, at: Span, msg: Message) {
        self.late.name_clashes.push(NotedError { at, msg });
    }

    /// Reports the errors of dotty's `PostTyper` noted so far if the first `typed` diagnostics,
    /// those of typing, hold no error.
    pub fn report_post_typer_errors(&mut self, typed: usize) {
        let noted = std::mem::take(&mut self.late.post_typer);
        if !self.diags.items[..typed].iter().any(|d| d.level == Level::Error) {
            noted.into_iter().for_each(|e| self.error_at(e.at, e.msg));
        }
    }

    /// Reports the errors of dotty's `RefChecks` noted while typing unit `typed`, then those of its
    /// `Erasure` for methods with context function results (`check_context_result_clashes`), and
    /// then those of its `ElimErasedValueType`, each if no error was reported before them, except in
    /// the files `suspended`, checked by their later run; none if the unit has another refusal (no
    /// `suspended`), which becomes an earlier error or refuses the unit.
    pub fn report_refchecks_errors(&mut self, typed: TNodeId, suspended: Option<Vec<usize>>) {
        let noted = std::mem::take(&mut self.late.refchecks);
        if let Some(suspended) = suspended
            && self.unsupported.is_none()
        {
            self.report_kept_errors(noted, &suspended);
            if !self.diags.has_errors() {
                self.check_context_result_clashes(typed);
            }
            let erasure = std::mem::take(&mut self.late.refchecks);
            self.report_kept_errors(erasure, &suspended);
            let clashes = std::mem::take(&mut self.late.name_clashes);
            self.report_kept_errors(clashes, &suspended);
        }
        self.late.name_clashes.clear();
        self.waiting_overrides.context_results.clear();
    }

    /// Reports `noted` but for the errors in the files `suspended` if no error was reported before.
    fn report_kept_errors(&mut self, mut noted: Vec<NotedError>, suspended: &[usize]) {
        noted.retain(|e| !suspended.contains(&self.file_of(e.at)));
        self.report_if_no_errors(noted, 0);
    }

    /// Reports at once the errors of dotty's `RefChecks` and then those of its
    /// `ElimErasedValueType` noted since `noted`, as errors of expansions `typeCheckErrors` lists,
    /// as for the classes of an expansion in the code of `typeChecks`; drops their pending checks of
    /// context function results.
    pub fn report_checks_since(&mut self, noted: DeferredMarks) {
        self.waiting_overrides.context_results.truncate(noted.context_results);
        let ref_checks: Vec<_> = self.late.refchecks.drain(noted.ref_checks..).collect();
        let clashes: Vec<_> = self.late.name_clashes.drain(noted.name_clashes..).collect();
        for e in ref_checks.into_iter().chain(clashes) {
            self.late.expansions.push(NotedText { at: e.at, text: e.msg.text.clone() });
            self.error_at(e.at, e.msg);
        }
    }

    /// Counts the errors of the phases after typing and the pending checks noted so far.
    pub fn deferred_marks(&self) -> DeferredMarks {
        DeferredMarks {
            post_typer: self.late.post_typer.len(),
            ref_checks: self.late.refchecks.len(),
            name_clashes: self.late.name_clashes.len(),
            val_params: self.waiting_overrides.val_params.len(),
            context_results: self.waiting_overrides.context_results.len(),
        }
    }

    /// Runs the `PostTyper` checks on `typed`, the code of `typeChecks`, if no error was reported
    /// from diagnostic `reported` on: its variances, applied types and `PolyFunction` types, and
    /// the errors noted since `noted`; then reports the `RefChecks` errors noted since `noted`,
    /// those of its `val` parameter checks included, if none was reported; drops those of
    /// `ElimErasedValueType`, which `typeChecks` does not run.
    pub fn report_deferred_errors_since(&mut self, typed: TNodeId, noted: DeferredMarks, reported: usize) {
        self.check_val_parameter_overrides(noted.val_params);
        let post_typer: Vec<_> = self.late.post_typer.drain(noted.post_typer..).collect();
        let ref_checks: Vec<_> = self.late.refchecks.drain(noted.ref_checks..).collect();
        self.late.name_clashes.truncate(noted.name_clashes);
        self.waiting_overrides.context_results.truncate(noted.context_results);
        if self.diags.items[reported..].iter().any(|d| d.level == Level::Error) {
            return;
        }
        self.check_variances(typed);
        self.check_applied_types(typed);
        self.check_poly_function_types(typed);
        for e in post_typer {
            self.error_at(e.at, e.msg);
        }
        self.report_if_no_errors(ref_checks, reported);
    }

    /// Reports `noted` if no error was reported from diagnostic `reported` on.
    fn report_if_no_errors(&mut self, noted: Vec<NotedError>, reported: usize) {
        if self.diags.items[reported..].iter().any(|d| d.level == Level::Error) {
            return;
        }
        for e in noted {
            self.error_at(e.at, e.msg);
        }
    }
}
