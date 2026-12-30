// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! The calls that failed also on their qualifier converted, and their errors.

use super::super::Typer;
use super::super::repeated_arg_errors::AloneErrors;
use super::Call;
use crate::tpd::{TNodeId, Tree as T};
use syntax::diag::{Diagnostic, ErrorMessageId};
use tasty::TypeId;

impl Typer<'_> {
    /// Applies `fun` to the arguments of `call`, which failed also on its qualifier viewed, for its
    /// errors; in the code of `typeChecks` those of its arguments typed without expected types
    /// come first, where dotty lists them (`alone_errors`). Of arguments passed as their tuple dotty
    /// lists these too: it types them again apart from the tuple, for `a.m(missing, 2)` with
    /// `def m(x: Int)`, and with it unless the tuple has errors inside. The errors are
    /// not listed for the elements of a tuple passed apart, nor with an error of the parameters of a
    /// function value.
    pub fn failed_applied(&mut self, call: Call, fun: TNodeId) -> TNodeId {
        let alone = self.failure(call, fun);
        self.late_views.alone_listed = None;
        self.late_views.functions_listed = false;
        let (start, passed) = (self.diags.items.len(), self.protos[call.proto].args.len());
        let tree = self.applied_and_checked(call, fun);
        if self.checked_code.is_none() {
            return tree;
        }
        let now = self.protos[call.proto].args.len();
        let listed_functions = self.late_views.functions_listed && now == passed;
        if now > passed || !listed_functions && self.has_function_params_error(start) {
            self.unlisted_messages();
        }
        if alone.is_empty() {
            return tree;
        }
        let listed = match self.late_views.alone_listed {
            Some(AloneErrors::None) if now < passed => Some(AloneErrors::Listed),
            listed => listed,
        };
        match listed {
            Some(AloneErrors::Listed) => {
                let times = if now < passed && self.late_views.alone_listed == listed { 2 } else { 1 };
                let errors = std::iter::repeat_n(alone, times).flatten();
                drop(self.diags.items.splice(start..start, errors));
            }
            Some(AloneErrors::None) => {}
            Some(AloneErrors::Unknown) | None => self.unlisted_messages(),
        }
        tree
    }

    /// Tells whether one of the errors since `start` is of the parameters of a function value: their
    /// number, or one without a type.
    fn has_function_params_error(&self, start: usize) -> bool {
        self.diags.items[start..].iter().any(|d| {
            d.id.as_ref().is_some_and(|id| {
                matches!(
                    id.code,
                    ErrorMessageId::WrongNumberOfParameters
                        | ErrorMessageId::AnonymousFunctionMissingParamType
                )
            })
        })
    }

    /// Records that `call` of `fun` failed also on its qualifier viewed, with the errors of its
    /// arguments typed without expected types for that (`qualifier_view`).
    pub fn note_failed(&mut self, call: Call, fun: TNodeId) {
        let from = self.failing_type(fun);
        let alone = std::mem::take(&mut self.late_views.alone);
        self.late_views.failed.insert((call.fun, from), alone);
    }

    /// Tells whether `note_failed` recorded `call` of a function of the type of `fun`.
    pub fn failed_before(&mut self, call: Call, fun: TNodeId) -> bool {
        if self.late_views.failed.is_empty() {
            return false;
        }
        let from = self.failing_type(fun);
        self.late_views.failed.contains_key(&(call.fun, from))
    }

    /// Gives the errors `note_failed` recorded with `call` of a function of the type of `fun`.
    fn failure(&mut self, call: Call, fun: TNodeId) -> Vec<Diagnostic> {
        let from = self.failing_type(fun);
        self.late_views.failed.get(&(call.fun, from)).cloned().unwrap_or_default()
    }

    /// The type of the qualifier of `fun`, of `fun` if it is no selection.
    fn failing_type(&mut self, fun: TNodeId) -> TypeId {
        let select = self.retried_select(fun).unwrap_or(fun);
        let from = match *self.tpd.tree(select) {
            T::Select { qualifier, .. } => qualifier,
            _ => fun,
        };
        let tpe = self.tpd.tpe(from);
        self.zonk(tpe)
    }
}
