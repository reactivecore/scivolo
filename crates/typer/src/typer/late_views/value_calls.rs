// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Calls of a value, retried on the value or its qualifier converted.

use super::super::{Typer, callee::Callee};
use super::Call;
use super::trial::CallTrial;
use crate::tpd::TNodeId;

impl Typer<'_> {
    /// Adapts `f`, the function of `call`, to its arguments (`callee_of_args`), each application to
    /// a leading `using` clause in turn. A value whose `apply` does not take the arguments, by the
    /// choice among overloaded ones or for a missing `using` argument, is converted to one with an
    /// `apply` that does, else its own qualifier is, as `x` of `x.m(true)` for `val m: Foo` of
    /// `class Foo { def apply(using Miss)(s: String) }` and a view of `x` with `def m(b: Boolean)`:
    /// the whole call is then `Done` (dotty's `tryInsertApplyOrImplicit`).
    pub fn callee_or_viewed(&mut self, call: Call, f: TNodeId) -> Callee {
        let f = self.value_type_applied(f);
        let callee = match self.is_applied_value(f) && !self.failed_before(call, f) {
            true => self.value_callee_or_viewed(call, f),
            false => self.callee_of_args(call, f),
        };
        match callee {
            Callee::Applied(f) => self.callee_or_viewed(call, f),
            callee => callee,
        }
    }

    /// Adapts value `f` as `callee_or_viewed` does.
    fn value_callee_or_viewed(&mut self, call: Call, f: TNodeId) -> Callee {
        let trial = CallTrial::start_keeping_args(self, call.proto);
        let callee = self.callee_of_args(call, f);
        let failed = matches!(callee, Callee::Failed(_)) || trial.reported(self);
        if !failed || trial.refused(self) {
            trial.succeed(self, call.proto);
            return callee;
        }

        trial.undo(self, call.proto);
        let apply = self.applied_value(f, call.fun_ctx);
        if let Some(tree) = apply.and_then(|r| self.viewed_call(call, r)) {
            return Callee::Done(tree);
        }
        let own = self.retried_selection(f, call.fun_ctx);
        if let Some(tree) = own.and_then(|r| self.viewed_call(call, r)) {
            return Callee::Done(tree);
        }
        self.note_failed(call, f);
        self.callee_of_args(call, f)
    }
}
