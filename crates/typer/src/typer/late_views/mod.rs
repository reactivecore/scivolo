// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Calls that fail typed again on their qualifier converted (dotty's `typedApply` with
//! `tryWithImplicitOnQualifier` as the fallback of `tryEither`).

mod arg_outcomes;
mod chosen;
mod failed;
mod mark;
mod method_args;
mod retried;
pub(super) mod trial;
mod unadapted;
mod value_calls;

use super::{Pt, Typer, callee::Callee, implicits::QualifierView, repeated_arg_errors::AloneErrors};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use arg_outcomes::ArgOutcome;
pub use chosen::Chosen;
pub use retried::Retried;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::NodeId;
use syntax::diag::Diagnostic;
use tasty::TypeId;
use trial::{CallTrial, TrialArgs};
use unadapted::{Captured, Unadapted};

/// The selections to be typed with a view of their qualifier, and those typed with one; the
/// references to several alternatives that are not applied; the calls, by their function and the
/// type it is selected from, that failed also on their qualifier converted while the outermost
/// application open was typed, with the errors of their arguments typed without expected types;
/// these errors of the call typed last, whether a function argument of it has an error inside
/// its body, whether dotty lists the errors, and whether its function arguments' errors are all
/// reported; whether typing the arguments of a call of an overloaded method reported an error, and
/// whether the tuple that the arguments of the call typed last were passed as has an error inside;
/// the prototypes of the calls tried that keep their typed arguments, those of one method that
/// keep them before their adaptation, and those whose typed arguments are kept from a failed call;
/// the argument whose typing is to record it before its adaptation, and that record; how the
/// arguments of the calls tried fared.
#[derive(Default)]
pub struct LateViews {
    overloaded: FxHashSet<NodeId>,
    forced: FxHashMap<NodeId, (TNodeId, QualifierView)>,
    viewed: FxHashSet<TNodeId>,
    failed: FxHashMap<(NodeId, TypeId), Vec<Diagnostic>>,
    pub alone: Vec<Diagnostic>,
    pub function_errs: bool,
    pub alone_listed: Option<AloneErrors>,
    pub functions_listed: bool,
    pub pretyping_errs: bool,
    pub tuple_errs: bool,
    open: usize,
    trials: FxHashMap<usize, Option<TrialArgs>>,
    unadapted: FxHashMap<usize, Unadapted>,
    kept: FxHashSet<usize>,
    capture: Option<NodeId>,
    captured: Option<Captured>,
    typed_args: FxHashMap<(usize, NodeId), ArgOutcome>,
}

impl LateViews {
    /// Takes the view selection `id` is to be typed with, and its typed qualifier.
    pub fn take_forced(&mut self, id: NodeId) -> Option<(TNodeId, QualifierView)> {
        self.forced.remove(&id)
    }

    /// Records that `id` refers to several alternatives and is not applied, while a call is tried.
    pub fn note_overloaded(&mut self, id: NodeId) {
        if !self.trials.is_empty() {
            self.overloaded.insert(id);
        }
    }

    /// Tells whether `note_overloaded` recorded `id`.
    pub fn is_overloaded(&self, id: NodeId) -> bool {
        self.overloaded.contains(&id)
    }

    /// Tells whether the call to the arguments of `proto` is tried.
    pub fn is_tried(&self, proto: usize) -> bool {
        self.trials.contains_key(&proto)
    }

    /// Tells whether the typed arguments of `proto` are those a failed call to them kept.
    pub fn kept_args(&self, proto: usize) -> bool {
        self.kept.contains(&proto)
    }
}

/// An application `fun(args)` at `id`, its arguments in `proto`: what it is expected to be, the
/// context of its function, that context outside extension method receivers, and the context of
/// its arguments.
#[derive(Clone, Copy)]
pub struct Call {
    pub id: NodeId,
    pub fun: NodeId,
    pub proto: usize,
    pub pt: Pt,
    pub fun_ctx: Ctx,
    pub plain_ctx: Ctx,
    pub ctx: Ctx,
}

impl Typer<'_> {
    /// Types application `call`: its function, adapted to the arguments, then the function applied
    /// to them. Where one of these fails, the call is undone and typed again on the qualifier of the
    /// function converted, or as a call of an extension method; if that fails too, it is typed as
    /// first tried, for its errors (dotty's `realApply`). A call that failed in both ways is not
    /// converted again while the outermost application is typed.
    pub fn typed_application(&mut self, call: Call) -> TNodeId {
        self.late_views.open += 1;
        let f = self.typed(call.fun, Pt::Fun(call.proto), call.fun_ctx);
        self.check_selected_from_error(f);
        let tree = match self.callee_or_viewed(call, f) {
            Callee::Function(fun) => self.applied_or_viewed(call, fun),
            Callee::Done(tree) | Callee::Failed(tree) | Callee::Applied(tree) => tree,
        };
        self.late_views.open -= 1;
        if self.late_views.open == 0 {
            self.late_views.failed.clear();
        }
        tree
    }

    /// Applies `fun`, adapted to the arguments of `call`, to them. If it is a selection, also with
    /// inferred type arguments, and the call fails, as `n.max(big)` with `n: Int` and
    /// `big: BigInt`, the call is typed on its qualifier viewed (dotty's
    /// `tryWithImplicitOnQualifier`); a call refused is kept.
    fn applied_or_viewed(&mut self, call: Call, fun: TNodeId) -> TNodeId {
        let applies_receiver = self.is_extension_apply(Pt::Fun(call.proto));
        if applies_receiver || self.retried_select(fun).is_none() {
            return self.applied_and_checked(call, fun);
        }
        if self.failed_before(call, fun) {
            return self.failed_applied(call, fun);
        }
        let trial = CallTrial::start_keeping_unadapted(self, call.proto);
        let passed = self.protos[call.proto].args.len();
        (self.late_views.function_errs, self.late_views.alone_listed) = (false, None);
        let tree = self.applied_and_checked(call, fun);
        if !trial.failed(self, tree) || trial.refused(self) {
            trial.succeed(self, call.proto);
            return tree;
        }

        let tupled = self.protos[call.proto].args.len() < passed;
        self.late_views.tuple_errs = tupled && self.late_views.alone_listed == Some(AloneErrors::None);
        trial.undo(self, call.proto);
        let viewable = !std::mem::take(&mut self.late_views.function_errs);
        let retried = viewable.then(|| self.retried_selection(fun, call.fun_ctx)).flatten();
        if let Some(tree) = retried.and_then(|r| self.viewed_call(call, r)) {
            self.forget_structural(fun);
            return tree;
        }
        self.note_failed(call, fun);
        self.failed_applied(call, fun)
    }

    /// Applies `fun` to the arguments of `call` and checks an infix call that does not fail
    /// (dotty's `checkValidInfix` in `typedInfixOp`).
    pub fn applied_and_checked(&mut self, call: Call, fun: TNodeId) -> TNodeId {
        let tree = self.apply_to_args(call, fun);
        let method = self.tpd.sym(self.tpd.meth_part(fun));
        if !self.is_error(tree) && self.is_invalid_infix(call.id, call.fun, method) {
            return self.unsupported(call.id, "alphanumeric infix operator under -source future");
        }
        tree
    }
}
