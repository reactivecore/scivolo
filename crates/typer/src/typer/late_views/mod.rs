// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Views on the qualifier of a call tried after the call failed (dotty's `typedApply` with
//! `tryWithImplicitOnQualifier` as the fallback of `tryEither`).

mod arg_outcomes;
mod chosen;
mod inserted_apply;
mod mark;
pub(super) mod trial;
mod unadapted;

use super::{Pt, Typer, implicits::QualifierView};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use arg_outcomes::ArgOutcome;
pub use chosen::Chosen;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::NodeId;
use tasty::{SymbolId, TypeId};
use trial::{CallTrial, TrialArgs};
use unadapted::{Captured, Unadapted};

/// The selections whose qualifier view waits for their call to fail, those retyped with one, and
/// those whose call failed while the outermost application open was typed; the prototypes of the
/// calls tried that keep their typed arguments, those of one method that keep them before their
/// adaptation, and of those failed that kept them; the argument and prototype whose typing is to
/// record it before its adaptation, and that record; how the arguments of the calls tried fared.
#[derive(Default)]
pub struct LateViews {
    calls: FxHashSet<NodeId>,
    deferred: FxHashMap<NodeId, Deferred>,
    forced: FxHashMap<NodeId, (TNodeId, QualifierView)>,
    failed: FxHashSet<NodeId>,
    open: usize,
    trials: FxHashMap<usize, Option<TrialArgs>>,
    unadapted: FxHashMap<usize, Unadapted>,
    kept: FxHashSet<usize>,
    capture: Option<(NodeId, usize)>,
    captured: Option<Captured>,
    typed_args: FxHashMap<(usize, NodeId), ArgOutcome>,
}

/// A selection `qual.name` of members `syms` as seen from `prefix`, called with arguments.
pub struct Deferred {
    qual: TNodeId,
    prefix: TypeId,
    syms: Vec<SymbolId>,
    name: String,
    ctx: Ctx,
}

impl LateViews {
    /// Tells whether `id` is the function of a call being typed, which tries a qualifier view
    /// only if it fails.
    pub fn is_call(&self, id: NodeId) -> bool {
        self.calls.contains(&id)
    }

    /// Records that selection `id` tries the qualifier view `d` only if its call fails.
    pub fn defer(&mut self, id: NodeId, d: Deferred) {
        self.deferred.insert(id, d);
    }

    /// Takes the view selection `id` is to be retyped with, and its typed qualifier.
    pub fn take_forced(&mut self, id: NodeId) -> Option<(TNodeId, QualifierView)> {
        self.forced.remove(&id)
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
    /// Gives the qualifier view of selection `qual.name` of `syms`, members of `prefix`, that
    /// waits for the call to the arguments of `pt` to fail; `None` if `qualifier_view` would try
    /// none.
    pub fn deferred_view(
        &mut self,
        (qual, prefix): (TNodeId, TypeId),
        syms: &[SymbolId],
        name: &str,
        pt: Pt,
        ctx: Ctx,
    ) -> Option<Deferred> {
        let Pt::Fun(proto) = pt else { return None };
        self.viewed_args((prefix, syms), name, proto, ctx)?;
        Some(Deferred { qual, prefix, syms: syms.to_vec(), name: name.to_owned(), ctx })
    }

    /// Types application `call`, a qualifier view of its function deferred until the call fails.
    /// A call that failed is not tried again while the outermost application is typed.
    pub fn typed_application(&mut self, call: Call) -> TNodeId {
        self.late_views.open += 1;
        let f = self.typed_callee(call.fun, Pt::Fun(call.proto), call.fun_ctx);
        let tree = self.call_or_viewed(call, f);
        self.late_views.open -= 1;
        if self.late_views.open == 0 {
            self.late_views.failed.clear();
        }
        tree
    }

    /// Types `fun`, the function of a call, with expected type `pt`, a selection's qualifier
    /// view deferred until the call fails.
    fn typed_callee(&mut self, fun: NodeId, pt: Pt, ctx: Ctx) -> TNodeId {
        let fresh = self.late_views.calls.insert(fun);
        let f = self.typed(fun, pt, ctx);
        if fresh {
            self.late_views.calls.remove(&fun);
        }
        f
    }

    /// Types `call` of its function typed as `f`: if the function is a selection whose qualifier
    /// view was deferred and the call fails, as `n.max(big)` with `n: Int` and `big: BigInt`,
    /// the call is undone, and typed again on the qualifier converted or as an extension call if
    /// a view applies (dotty's `tryWithImplicitOnQualifier`), else on the value of the function
    /// converted to have an `apply` for the arguments; a call refused, or not tried again
    /// (`is_call_retried`), is kept.
    fn call_or_viewed(&mut self, call: Call, f: TNodeId) -> TNodeId {
        let Some(d) = self.late_views.deferred.remove(&call.fun) else { return self.call_of_value(call, f) };
        if let Some(chosen) = self.tpd.sym(self.tpd.meth_part(f))
            && !self.is_call_retried((d.prefix, &[chosen]), call.proto)
        {
            return self.typed_call(call, f);
        }
        if !self.late_views.failed.contains(&call.fun) {
            let trial = CallTrial::start_keeping_unadapted(self, call.proto);
            let tree = self.typed_call(call, f);
            if !trial.failed(self, tree) || trial.refused(self) {
                trial.succeed(self, call.proto);
                return tree;
            }
            trial.undo(self, call.proto);
            self.late_views.failed.insert(call.fun);
        }

        let pt = Pt::Fun(call.proto);
        let Some(view) = self.qualifier_view(d.qual, (d.prefix, &d.syms), &d.name, pt, d.ctx) else {
            return match self.applied_value(f) {
                Some(value) => self.viewed_value(call, f, value),
                None => self.typed_call(call, f),
            };
        };
        self.viewed_call(call, f, d.qual, view)
    }

    /// Types `call` with the view `view` of its qualifier `qual`, or with its first errors, those of
    /// function `f`, if the extension method of an implicit value fails too.
    fn viewed_call(&mut self, call: Call, f: TNodeId, qual: TNodeId, view: QualifierView) -> TNodeId {
        let implicit = matches!(view, QualifierView::Implicit(_));
        self.late_views.forced.insert(call.fun, (qual, view));
        let viewed = |t: &mut Self| {
            t.refusing_only(|t| {
                let f = t.typed(call.fun, Pt::Fun(call.proto), call.fun_ctx);
                t.typed_call(call, f)
            })
        };
        if implicit { self.call_or_first_errors(call, f, viewed) } else { viewed(self) }
    }

    /// Types `call` by `viewed`, the call of an extension method of an implicit value; if that fails
    /// too, by its function `f` again for its first errors, as `A1().foo(true)` for `class A1 { def
    /// foo(i: Int) }` beside a given `extension (a: A1) def foo(s: String)` (dotty's
    /// `tryWithImplicitOnQualifier` failing).
    fn call_or_first_errors(
        &mut self,
        call: Call,
        f: TNodeId,
        viewed: impl FnOnce(&mut Self) -> TNodeId,
    ) -> TNodeId {
        let trial = CallTrial::start(self, call.proto);
        let tree = viewed(self);
        if !trial.failed(self, tree) || trial.refused(self) {
            trial.succeed(self, call.proto);
            return tree;
        }
        trial.undo(self, call.proto);
        self.typed_call(call, f)
    }
}
