// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! How the arguments of a call fared when typed against their parameter types, which decides
//! whether a view on the qualifier of the call may type them again (dotty's
//! `FunProto.hasErrorArg` and its cache of typed arguments).

use super::super::Typer;
use super::super::implicits::is_plain_arg;
use syntax::ast::{Ast, NodeId, Span, Tree};
use syntax::diag::Level;
use syntax::source::Offset;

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
    /// Reported an error or refusal only where it or a result of it is: typed again.
    Erroneous,
    /// Reported one inside it, as `"x"` in `Some("x")` for an `Option[Int]`: no view is tried.
    InnerError,
}

impl Typer<'_> {
    /// Records the reports before an argument is typed against its parameter type.
    pub fn arg_reports(&self) -> ArgReports {
        ArgReports { diags: self.diags.items.len(), unsupported: self.unsupported.clone() }
    }

    /// Records how argument `a` of `proto`, typed against its parameter type since `before`,
    /// fared: an error or refusal reported where `a` or a result of it is, as `w` in
    /// `if c then m else w` for an `M`, makes it erroneous, one elsewhere in it erroneous by
    /// itself (dotty's `FunProto.hasInnerErrors`, whose error subtrees of the argument's type are
    /// those results). Records nothing unless a trial of the call to `proto` is open.
    pub fn note_typed_arg(&mut self, (proto, a): (usize, NodeId), before: ArgReports) {
        if !self.late_views.trials.contains_key(&proto) {
            return;
        }
        let errors = self.diags.items[before.diags.min(self.diags.items.len())..]
            .iter()
            .filter(|d| d.level == Level::Error)
            .map(|d| (d.start, d.end));
        let refused = self.unsupported.as_ref().filter(|_| self.unsupported != before.unsupported);
        let mut reported: Vec<_> = errors.collect();
        reported.extend(refused.map(|(s, _)| (s.start(), s.end())));

        let mut results = Vec::new();
        if !reported.is_empty() {
            result_spans(self.ast, a, &mut results);
        }
        let outcome = match reported.is_empty() {
            true => ArgOutcome::Clean,
            false if reported.iter().all(|r| results.contains(r)) => ArgOutcome::Erroneous,
            false => ArgOutcome::InnerError,
        };
        self.late_views.typed_args.insert((proto, a), outcome);
    }

    /// Tells whether a view on the qualifier of the call to `proto`, which failed, may type its
    /// arguments again: none is erroneous by itself, and, unless the call kept them typed, each
    /// the call typed without a report is a literal or path, as `{ val v = 5; v }` typed against
    /// a `Long` is a `Long` but typed alone an `Int`.
    pub fn args_retypable(&self, proto: usize, kept: bool) -> bool {
        self.protos[proto].args.iter().all(|&a| match self.late_views.typed_args.get(&(proto, a)) {
            Some(ArgOutcome::InnerError) => false,
            Some(ArgOutcome::Clean) => kept || is_plain_arg(self.ast, a),
            _ => true,
        })
    }

    /// Forgets how the arguments of `proto` fared.
    pub fn forget_typed_args(&mut self, proto: usize) {
        for a in &self.protos[proto].args {
            self.late_views.typed_args.remove(&(proto, *a));
        }
    }
}

/// Collects the spans of `t` and of the trees an error in which makes `t` erroneous: a block's
/// result, a conditional's branches, a match's cases, a parenthesized or ascribed expression, a
/// function's body.
fn result_spans(ast: &Ast, t: NodeId, out: &mut Vec<(Offset, Offset)>) {
    let span = ast.span(t);
    out.push((span.start(), span.end()));
    match *ast.tree(t) {
        Tree::Block { expr: Some(expr), .. }
        | Tree::Parens { t: expr }
        | Tree::Typed { expr, .. }
        | Tree::Function { body: expr, .. } => result_spans(ast, expr, out),
        Tree::If { thenp, elsep, .. } => {
            result_spans(ast, thenp, out);
            elsep.into_iter().for_each(|e| result_spans(ast, e, out));
        }
        Tree::Match { cases, .. } => {
            for &c in ast.items(cases) {
                if let Tree::CaseDef { body, .. } = *ast.tree(c) {
                    result_spans(ast, body, out);
                }
            }
        }
        _ => {}
    }
}
