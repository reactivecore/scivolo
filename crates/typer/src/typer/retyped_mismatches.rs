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
    /// Errors the second typing reports again.
    Repeated,
    /// An error that keeps dotty from the second typing (`FunProto.hasInnerErrors`).
    Inner,
    /// Mismatches that may be of either kind.
    Unknown,
}

/// The error type dotty gives an erroneous tree.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ErrorType {
    /// That of the error reported at the tree of this start and end.
    Reported(u32, u32),
    /// `UnspecifiedErrorType`, of a call with an erroneous argument or a selection from an
    /// erroneous qualifier.
    Unspecified,
    /// Not known: the tree stands for a larger expression with an error in a part of it.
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
            None => ArgErrors::Unknown,
            Some(true) => ArgErrors::Inner,
            Some(false) if unknown => ArgErrors::Unknown,
            Some(false) => ArgErrors::Repeated,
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

    /// Tells whether an error inside `arg` keeps dotty from typing it again: an erroneous tree of
    /// another span than `arg`'s and another error type, but for the mismatches at `retyped`
    /// (dotty's `hasInnerErrors`); `None` if an error type is not known.
    fn has_inner_errors(&mut self, arg: TNodeId, retyped: &[Span]) -> Option<bool> {
        let span = self.tpd.span(arg);
        match *self.tpd.tree(arg) {
            T::Typed { expr, .. } | T::NamedArg { arg: expr, .. } => {
                return self.has_inner_errors(expr, retyped);
            }
            T::Block { stats, expr } if matches!(self.tpd.tree(expr), T::Closure { .. }) => {
                let bodies = self.closure_bodies(self.tpd.items(stats));
                let inner = bodies.into_iter().map(|b| self.has_inner_errors(b, retyped));
                return inner.collect::<Option<Vec<_>>>().map(|inner| inner.contains(&true));
            }
            T::Select { qualifier, .. } if same_span(self.tpd.span(qualifier), span) => {
                return self.has_inner_errors(qualifier, retyped);
            }
            T::Apply { args, .. } => {
                let adapted = self.tpd.items(args).iter().find(|&&a| same_span(self.tpd.span(a), span));
                if let Some(&adapted) = adapted {
                    return self.has_inner_errors(adapted, retyped);
                }
            }
            _ => {}
        }

        let own = self.error_type(arg);
        let mut inner = false;
        for t in self.tpd.subtrees(arg) {
            let at = self.tpd.span(t);
            if same_span(at, span) || self.is_error_leaf(t) && has_span(retyped, at) {
                continue;
            }
            match self.error_type(t) {
                Some(ErrorType::Unknown) => return None,
                error => inner |= error.is_some() && error != own,
            }
        }
        match own {
            Some(ErrorType::Unknown) => None,
            _ => Some(inner),
        }
    }

    /// Determines the error type dotty gives `t`; `None` for one it gives another type. That of a
    /// conditional or match is its first branch's, as an error type and a type join to the first.
    fn error_type(&mut self, t: TNodeId) -> Option<ErrorType> {
        if self.is_error_leaf(t) {
            let at = self.tpd.span(t);
            return Some(match self.reports_at(at) {
                true => ErrorType::Reported(at.start(), at.end()),
                false => ErrorType::Unknown,
            });
        }
        let unspecified = |e: ErrorType| match e {
            ErrorType::Unknown => e,
            _ => ErrorType::Unspecified,
        };
        match *self.tpd.tree(t) {
            T::Apply { fun, args } => {
                let args = self.tpd.items(args).to_vec();
                let from_args =
                    |t: &mut Self| args.into_iter().find_map(|a| t.error_type(a)).map(unspecified);
                self.error_type(fun).or_else(|| from_args(self))
            }
            T::TypeApply { fun, .. } => self.error_type(fun),
            T::Select { qualifier, .. } => self.error_type(qualifier).map(unspecified),
            T::NamedArg { arg, .. } => self.error_type(arg),
            T::If { thenp, .. } => self.error_type(thenp),
            T::Match { cases, .. } => self.tpd.items(cases).first().copied().and_then(|c| self.error_type(c)),
            T::CaseDef { body, .. } => self.error_type(body),
            T::Block { expr, .. } => self.error_type(expr),
            _ => None,
        }
    }

    /// Tells whether an error was reported at `at`, or a missing implicit argument at its end.
    fn reports_at(&self, at: Span) -> bool {
        self.diags.items.iter().any(|d| {
            let implicit = d.id.as_ref().is_some_and(|id| id.code == ErrorMessageId::MissingImplicitArgument);
            d.level == Level::Error && d.end == at.end() && (d.start == at.start() || implicit)
        })
    }

    /// Whether `t` stands for the code an error was reported at (`error_tree`).
    fn is_error_leaf(&self, t: TNodeId) -> bool {
        matches!(*self.tpd.tree(t), T::Ident { name } if self.names.text(name.name) == nme::ERROR)
    }
}

/// Whether one of `spans` starts and ends where `at` does.
fn has_span(spans: &[Span], at: Span) -> bool {
    spans.iter().any(|&s| same_span(s, at))
}

/// Whether `a` and `b` start and end at the same places.
fn same_span(a: Span, b: Span) -> bool {
    (a.start(), a.end()) == (b.start(), b.end())
}
