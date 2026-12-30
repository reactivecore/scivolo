// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Errors inside an argument that keep dotty from typing the arguments of a failed call again.

use super::Typer;
use super::retyped_mismatches::same_span;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Span, Tree};
use syntax::diag::{Diagnostic, ErrorMessageId, Level};
use tasty::{Type, TypeId};

/// The error type dotty gives an erroneous tree.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ErrorType {
    /// That of the error reported at the tree of this start and end.
    Reported(u32, u32),
    /// `UnspecifiedErrorType`, of a call with an erroneous argument, a selection from an
    /// erroneous qualifier, or a function not chosen for an error of an argument.
    Unspecified,
    /// Not known: the tree stands for a larger expression with an error in a part of it.
    Unknown,
}

impl Typer<'_> {
    /// Tells whether an error inside `arg` keeps dotty from typing it again: an erroneous tree of
    /// another span than `arg`'s and another error type, but for the mismatches at `retyped`, which
    /// require `arg`'s expected type (dotty's `hasInnerErrors`); `None` if an error type is not
    /// known.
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
            if same_span(at, span) {
                continue;
            }
            match self.error_type(t) {
                Some(ErrorType::Reported(start, end))
                    if retyped.iter().any(|r| (r.start(), r.end()) == (start, end)) => {}
                Some(ErrorType::Unknown) => return None,
                error => inner |= error.is_some() && error != own,
            }
        }
        match own {
            Some(ErrorType::Unknown) => None,
            _ => Some(inner),
        }
    }

    /// Tells whether one of `args` is a named function value or case lambda with an error inside,
    /// also in its parameters or its whole body, as `x = _.length` for an `Int => Int`, so that
    /// dotty converts no qualifier for the call: the argument is the `NamedArg` there
    /// (`FunProto.hasInnerErrors`).
    pub fn named_function_errs(&self, args: &[NodeId]) -> bool {
        args.iter().any(|&a| {
            let Tree::NamedArg { arg, .. } = *self.ast.tree(a) else { return false };
            let at = self.ast.span(arg);
            let whole = |d: &Diagnostic| {
                let mismatch = d.id.as_ref().is_some_and(|id| id.code == ErrorMessageId::TypeMismatch);
                mismatch && (d.start, d.end) == (at.start(), at.end())
            };
            matches!(self.ast.tree(arg), Tree::Function { .. } | Tree::Match { selector: None, .. })
                && self.has_error_in(at)
                && !self.diags.items.iter().any(|d| d.level == Level::Error && whole(d))
        })
    }

    /// Determines the error type dotty gives `t`; `None` for one it gives another type. That of a
    /// cast to an erroneous type is that of the type; that of a conditional, match or `try` that of
    /// its branches joined (`joined_error_type`).
    fn error_type(&mut self, t: TNodeId) -> Option<ErrorType> {
        if self.is_error_leaf(t) {
            let at = self.tpd.span(t);
            return Some(match self.reports_at(at) {
                true => ErrorType::Reported(at.start(), at.end()),
                false if self.has_error_in(at) => ErrorType::Unknown,
                false => ErrorType::Unspecified,
            });
        }
        let unspecified = |e: ErrorType| match e {
            ErrorType::Unknown => e,
            _ => ErrorType::Unspecified,
        };
        match *self.tpd.tree(t) {
            T::Apply { fun, args } => {
                let args: Vec<TNodeId> =
                    self.tpd.items(args).to_vec().into_iter().flat_map(|a| self.passed_args(a)).collect();
                let from_args =
                    |t: &mut Self| args.into_iter().find_map(|a| t.error_type(a)).map(unspecified);
                self.error_type(fun).or_else(|| from_args(self))
            }
            T::TypeApply { fun, args } => {
                let args = self.tpd.items(args).to_vec();
                let cast = *self.u.ty(self.tpd.tpe(t)) == Type::Error;
                self.error_type(fun)
                    .or_else(|| args.into_iter().filter(|_| cast).find_map(|a| self.error_type(a)))
            }
            T::Select { qualifier, .. } => self.error_type(qualifier).map(unspecified),
            T::NamedArg { arg, .. } => self.error_type(arg),
            T::If { thenp, elsep, .. } => self.joined_error_type(&[thenp, elsep]),
            T::Match { cases, .. } => {
                let cases = self.tpd.items(cases).to_vec();
                self.joined_error_type(&cases)
            }
            T::Try { expr, cases, .. } => self.joined_error_type(&[&[expr], self.tpd.items(cases)].concat()),
            T::CaseDef { body, .. } => self.error_type(body),
            T::Block { expr, .. } => self.error_type(expr),
            _ => None,
        }
    }

    /// Determines the error type dotty's `lub` gives `branches`; `None` for another type. An error
    /// type joined to the branches before it is dropped after one of a type that is no singleton,
    /// as `Int` of `if c then f(1) else missing`, not after `1` or `x`.
    fn joined_error_type(&mut self, branches: &[TNodeId]) -> Option<ErrorType> {
        for &branch in branches {
            if let Some(error) = self.error_type(branch) {
                return Some(error);
            }
            let tpe = self.branch_type(branch);
            if !self.u.is_nothing(tpe) && self.u.widen(tpe) == tpe {
                return None;
            }
        }
        None
    }

    /// Gives the type of a branch, of a case that of its body.
    fn branch_type(&mut self, branch: TNodeId) -> TypeId {
        let mut value = branch;
        while let T::CaseDef { body: inner, .. } | T::Block { expr: inner, .. } = *self.tpd.tree(value) {
            value = inner;
        }
        self.tpd.tpe(value)
    }

    /// Gives argument `arg` of a call as passed, the elements of a repeated parameter's sequence.
    fn passed_args(&self, arg: TNodeId) -> Vec<TNodeId> {
        match *self.tpd.tree(arg) {
            T::Typed { expr, .. } => match *self.tpd.tree(expr) {
                T::SeqLiteral { elems, .. } => self.tpd.items(elems).to_vec(),
                _ => vec![arg],
            },
            _ => vec![arg],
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
