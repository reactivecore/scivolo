// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Mismatches inside an argument of a failed call that dotty reports again when it types the
//! argument again.

use super::Typer;
use super::param_origins::{CallParam, Relation};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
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
    /// Mismatches the second typing reports again.
    Repeated,
    /// An error that keeps dotty from the second typing (`FunProto.hasInnerErrors`).
    Inner,
    /// Mismatches that may be of either kind.
    Unknown,
    /// Other errors, whose place in the reports of a second typing is not known.
    Other,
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
        for (at, required) in self.leaf_errors(arg) {
            if has_span(&own, at) && required.is_some() {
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
        match self.has_inner_errors(arg, &retyped) {
            true => ArgErrors::Inner,
            false if retyped.is_empty() => ArgErrors::Other,
            false if unknown || others => ArgErrors::Unknown,
            false => ArgErrors::Repeated,
        }
    }

    /// Collects the places of the errors reported at trees inside `arg`, with the required type
    /// of a mismatch as shown.
    fn leaf_errors(&mut self, arg: TNodeId) -> Vec<(Span, Option<String>)> {
        let mut found = Vec::new();
        for t in self.tpd.subtrees(arg).into_iter().filter(|&t| self.is_error_leaf(t)) {
            let at = self.tpd.span(t);
            let error =
                |d: &&Diagnostic| d.level == Level::Error && (d.start, d.end) == (at.start(), at.end());
            let Some(d) = self.diags.items.iter().rfind(error) else { continue };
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

    /// Tells whether an error inside `arg` keeps dotty from typing it again: an erroneous tree of
    /// another span than `arg`'s, but for the mismatches at `retyped` and, in an erroneous `arg`,
    /// erroneous calls, which have the same type (dotty's `hasInnerErrors`).
    fn has_inner_errors(&mut self, arg: TNodeId, retyped: &[Span]) -> bool {
        match *self.tpd.tree(arg) {
            T::Typed { expr, .. } => return self.has_inner_errors(expr, retyped),
            T::Block { stats, expr } if matches!(self.tpd.tree(expr), T::Closure { .. }) => {
                let bodies = self.closure_bodies(self.tpd.items(stats));
                return bodies.into_iter().any(|b| self.has_inner_errors(b, retyped));
            }
            _ => {}
        }
        let span = self.tpd.span(arg);
        let same_type = self.has_erroneous_value(arg);
        self.tpd.subtrees(arg).into_iter().any(|t| {
            let at = self.tpd.span(t);
            if same_span(at, span) || self.tpd.get(t).tpe.is_none() || !self.is_error(t) {
                return false;
            }
            match self.is_error_leaf(t) {
                true => !has_span(retyped, at),
                false => !same_type,
            }
        })
    }

    /// Whether dotty gives `t` the type of an erroneous call: a call with an erroneous argument or
    /// function, or a tree whose value is one.
    fn has_erroneous_value(&mut self, t: TNodeId) -> bool {
        if self.is_error_leaf(t) {
            return false;
        }
        if self.tpd.get(t).tpe.is_some() && self.is_error(t) {
            return true;
        }
        let parts = match *self.tpd.tree(t) {
            T::Apply { fun, args } => [&[fun], self.tpd.items(args)].concat(),
            T::TypeApply { fun, .. } => vec![fun],
            T::Select { qualifier, .. } => vec![qualifier],
            T::NamedArg { arg, .. } => vec![arg],
            T::If { thenp, elsep, .. } => vec![thenp, elsep],
            T::Match { cases, .. } => self.tpd.items(cases).to_vec(),
            T::CaseDef { body, .. } => vec![body],
            T::Block { expr, .. } => vec![expr],
            _ => Vec::new(),
        };
        parts.into_iter().any(|p| self.has_erroneous_value(p))
    }

    /// Whether `t` stands for the code an error was reported at (`error_tree`).
    fn is_error_leaf(&self, t: TNodeId) -> bool {
        matches!(*self.tpd.tree(t), T::Ident { name } if self.names.text(name.name) == nme::ERROR)
    }
}

/// Whether one of `spans` starts and ends where `at` does.
pub fn has_span(spans: &[Span], at: Span) -> bool {
    spans.iter().any(|&s| same_span(s, at))
}

/// Whether `a` and `b` start and end at the same places.
fn same_span(a: Span, b: Span) -> bool {
    (a.start(), a.end()) == (b.start(), b.end())
}
