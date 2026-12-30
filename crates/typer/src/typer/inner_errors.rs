// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Errors inside an argument that keep dotty from typing the arguments of a failed call again.

use super::Typer;
use super::retyped_mismatches::{has_span, same_span};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::Span;
use syntax::diag::{ErrorMessageId, Level};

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

impl Typer<'_> {
    /// Tells whether an error inside `arg` keeps dotty from typing it again: an erroneous tree of
    /// another span than `arg`'s and another error type, but for the mismatches at `retyped`
    /// (dotty's `hasInnerErrors`); `None` if an error type is not known.
    pub fn has_inner_errors(&mut self, arg: TNodeId, retyped: &[Span]) -> Option<bool> {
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
    pub fn is_error_leaf(&self, t: TNodeId) -> bool {
        matches!(*self.tpd.tree(t), T::Ident { name } if self.names.text(name.name) == nme::ERROR)
    }
}
