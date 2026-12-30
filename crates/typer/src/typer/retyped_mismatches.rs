// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Mismatches inside an argument of a failed call that dotty reports again when it types the
//! argument again.

use super::Typer;
use super::param_origins::{CallParam, Relation};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::Span;
use syntax::diag::{Diagnostic, ErrorMessageId, Level};
use tasty::TypeId;

/// What dotty's `TypeMismatch` shows before the required type.
const REQUIRED: &str = "\nRequired: ";

/// What the errors of an argument of a failed call say about a second typing of the arguments.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArgErrors {
    /// None but a mismatch of the argument's own value, which a second typing does not report.
    Own,
    /// Errors the second typing reports again.
    Repeated,
    /// An error that keeps dotty from the second typing (`FunProto.hasInnerErrors`).
    Inner,
    /// Mismatches that may be of either kind.
    Unknown,
}

impl ArgErrors {
    /// Makes errors not known to be own ones unknown.
    pub fn in_unknown_place(self) -> Self {
        if self == ArgErrors::Own { self } else { ArgErrors::Unknown }
    }
}

impl Typer<'_> {
    /// Determines what the errors inside argument `arg`, passed to `param`, say about dotty
    /// typing it again. A mismatch does not keep dotty from it if it requires the type of `param`,
    /// as that of `"s"` in `w.m(w.n("s"))` where both methods take an `Int`: not if that shows as
    /// another type, else by the `Relation` of the parameters. Another error does unless `arg` has
    /// the same error type.
    pub fn arg_errors(&mut self, arg: TNodeId, param: CallParam) -> ArgErrors {
        let mut own = Vec::new();
        self.result_spans(arg, &mut own);
        let open = self.has_raw_vars(param.formal);
        let shown = if open { Vec::new() } else { self.shown_formal(param.formal) };
        let relations = self.nested_args(arg, param);
        let (mut retyped, mut others, mut unknown) = (Vec::new(), false, false);
        let mut own_mismatches = Vec::new();
        for (at, required) in self.leaf_errors(arg) {
            if has_span(&own, at) && required.is_some() {
                own_mismatches.push(at);
                continue;
            }
            let innermost = relations.iter().rfind(|(s, _)| same_span(*s, at));
            let relation = innermost.map_or(Relation::Unknown, |&(_, r)| r);
            if relation == Relation::Different || !required.is_some_and(|r| shown.contains(&r)) {
                others = true;
                continue;
            }
            retyped.push(at);
            unknown |= relation == Relation::Unknown;
        }

        if retyped.is_empty() && !others {
            return ArgErrors::Own;
        }
        if !self.is_function_value(arg) {
            retyped.extend(own_mismatches);
        }
        match self.has_inner_errors(arg, &retyped) {
            None => ArgErrors::Unknown,
            Some(true) => ArgErrors::Inner,
            Some(false) if unknown => ArgErrors::Unknown,
            Some(false) => ArgErrors::Repeated,
        }
    }

    /// Tells whether `arg`, also named, is a function value.
    fn is_function_value(&self, arg: TNodeId) -> bool {
        match *self.tpd.tree(arg) {
            T::NamedArg { arg, .. } => self.is_function_value(arg),
            T::Block { expr, .. } => matches!(self.tpd.tree(expr), T::Closure { .. }),
            _ => false,
        }
    }

    /// Collects the places of the errors reported at trees inside `arg`, with the required type
    /// of a mismatch as shown; a missing implicit argument is reported at the end of the tree.
    fn leaf_errors(&mut self, arg: TNodeId) -> Vec<(Span, Option<String>)> {
        let mut found = Vec::new();
        for t in self.tpd.subtrees(arg).into_iter().filter(|&t| self.is_error_leaf(t)) {
            let at = self.tpd.span(t);
            let error =
                |d: &&Diagnostic| d.level == Level::Error && (d.start, d.end) == (at.start(), at.end());
            let Some(d) = self.diags.items.iter().rfind(error) else {
                found.push((at, None));
                continue;
            };
            let mismatch = d.id.as_ref().is_some_and(|id| id.code == ErrorMessageId::TypeMismatch);
            let required = d.message.split_once(REQUIRED).filter(|_| mismatch);
            found.push((at, required.map(|(_, r)| r.lines().next().unwrap_or_default().to_owned())));
        }
        found
    }

    /// Shows parameter type `formal` in the ways a mismatch may show it.
    fn shown_formal(&mut self, formal: TypeId) -> Vec<String> {
        let widened = self.u.widen(formal);
        let shown = self.found_text(formal).unwrap_or_else(|| self.shown_found(formal, widened));
        vec![self.u.show_user(formal), shown]
    }
}

/// Whether one of `spans` starts and ends where `at` does.
pub fn has_span(spans: &[Span], at: Span) -> bool {
    spans.iter().any(|&s| same_span(s, at))
}

/// Whether `a` and `b` start and end at the same places.
pub fn same_span(a: Span, b: Span) -> bool {
    (a.start(), a.end()) == (b.start(), b.end())
}
