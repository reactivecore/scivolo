// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! How the arguments of a call fared when typed against their parameter types, which decides
//! whether a view on the qualifier of the call may type them again (dotty's cache of typed
//! arguments in `FunProto`).

use super::super::Typer;
use super::super::implicits::is_plain_arg;
use syntax::ast::Span;
use syntax::diag::Level;

/// The reports before an argument is typed: the number of diagnostics and the refusal.
pub struct ArgReports {
    diags: usize,
    unsupported: Option<(Span, String)>,
}

/// How an argument fared when typed against its parameter type.
#[derive(Clone, Copy)]
pub enum ArgOutcome {
    /// Typed without a report.
    Clean,
    /// Reported an error or refusal, as `"x"` in `Some("x")` for an `Option[Int]`: typed again
    /// against the parameter type of the view's member.
    Erroneous,
}

impl Typer<'_> {
    /// Records the reports before an argument is typed against its parameter type.
    pub fn arg_reports(&self) -> ArgReports {
        ArgReports { diags: self.diags.items.len(), unsupported: self.unsupported.clone() }
    }

    /// Records how argument `a` of `proto`, typed against its parameter type since `before`,
    /// fared: an error or refusal reported since makes it erroneous. Records nothing unless a
    /// trial of the call to `proto` is open.
    pub fn note_typed_arg(&mut self, (proto, a): (usize, syntax::ast::NodeId), before: ArgReports) {
        if !self.late_views.trials.contains_key(&proto) {
            return;
        }
        let errors = self.diags.items[before.diags.min(self.diags.items.len())..]
            .iter()
            .any(|d| d.level == Level::Error);
        let outcome = match errors || self.unsupported != before.unsupported {
            true => ArgOutcome::Erroneous,
            false => ArgOutcome::Clean,
        };
        self.late_views.typed_args.insert((proto, a), outcome);
    }

    /// Tells whether a view on the qualifier of the call to `proto`, which failed, may type its
    /// arguments again: unless the call kept them typed, each the call typed without a report is
    /// a literal or path, as `{ val v = 5; v }` typed against a `Long` is a `Long` but typed
    /// alone an `Int`.
    pub fn args_retypable(&self, proto: usize, kept: bool) -> bool {
        self.protos[proto].args.iter().all(|&a| match self.late_views.typed_args.get(&(proto, a)) {
            Some(ArgOutcome::Clean) => kept || is_plain_arg(self.ast, a),
            _ => true,
        })
    }

    /// Forgets the arguments of `proto` a failed call kept typed, so a call through a view types
    /// them again, the definitions entered under them forgotten.
    pub fn drop_kept_args(&mut self, proto: usize) {
        self.late_views.kept.remove(&proto);
        self.protos[proto].typed = None;
        let mut defined = Vec::new();
        for &a in &self.protos[proto].args {
            self.ast.for_each_tree(a, &mut |n| {
                if self.syms.by_tree.contains_key(&n) {
                    defined.push(n);
                }
                true
            });
        }
        self.forget_definitions(defined);
    }

    /// Forgets how the arguments of `proto` fared.
    pub fn forget_typed_args(&mut self, proto: usize) {
        for a in &self.protos[proto].args {
            self.late_views.typed_args.remove(&(proto, *a));
        }
    }
}
