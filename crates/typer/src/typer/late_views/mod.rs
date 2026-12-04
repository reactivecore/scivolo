// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Views on the qualifier of a call tried after the call failed (dotty's `typedApply` with
//! `tryWithImplicitOnQualifier` as the fallback of `tryEither`).

mod arg_outcomes;
mod inserted_apply;
mod mark;
mod trial;
mod unadapted;

use super::{Pt, Typer, implicits::QualifierView, overloads::Unchosen, report::TRIAL_FAILURES};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use arg_outcomes::ArgOutcome;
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

/// The alternative of an overloaded selection the arguments of its call choose.
pub enum Chosen {
    Sym(SymbolId),
    Unchosen(Unchosen),
    /// None, but a view on the qualifier applies; the selection is to be typed again with it.
    Viewed,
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

    /// Chooses the alternative of `syms`, members of `prefix`, that selection `id` denotes, as
    /// `choose_reference` does; if none applies to the arguments of `pt` and the selection's
    /// qualifier view was deferred, as `1.max(big)` with `big: BigInt`, the choice is undone
    /// and the view tried, to be typed with if it applies (dotty's `adaptOverloaded` falling back
    /// to `tryInsertImplicitOnQualifier`). A choice refused, or failed before, is not tried again.
    pub fn chosen_or_viewed(
        &mut self,
        id: NodeId,
        (syms, prefix): (&[SymbolId], TypeId),
        pt: Pt,
        ctx: Ctx,
    ) -> Chosen {
        let overloaded = self.late_views.deferred.get(&id).is_some_and(|d| d.syms.len() > 1);
        let deferred = if overloaded { self.late_views.deferred.remove(&id) } else { None };
        let (Pt::Fun(proto), Some(d)) = (pt, deferred) else {
            return self
                .choose_reference(id, (syms, Some(prefix)), pt, ctx)
                .map_or_else(Chosen::Unchosen, Chosen::Sym);
        };
        if !self.late_views.failed.contains(&id) {
            let trial = CallTrial::start_keeping_args(self, proto);
            let chosen = self.choose_reference(id, (syms, Some(prefix)), pt, ctx);
            if !chosen.as_ref().is_err_and(|e| TRIAL_FAILURES.contains(&e.what)) || trial.refused(self) {
                trial.succeed(self, proto);
                self.late_views.deferred.extend(chosen.is_ok().then_some((id, d)));
                return chosen.map_or_else(Chosen::Unchosen, Chosen::Sym);
            }
            trial.undo(self, proto);
            self.late_views.failed.insert(id);
        }

        if let Some(view) = self.qualifier_view(d.qual, (d.prefix, &d.syms), &d.name, pt, d.ctx) {
            self.late_views.forced.insert(id, (d.qual, view));
            return Chosen::Viewed;
        }
        self.choose_reference(id, (syms, Some(prefix)), pt, ctx).map_or_else(Chosen::Unchosen, Chosen::Sym)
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
    /// a view applies (dotty's `tryWithImplicitOnQualifier`); a call refused is kept.
    fn call_or_viewed(&mut self, call: Call, f: TNodeId) -> TNodeId {
        let Some(d) = self.late_views.deferred.remove(&call.fun) else { return self.call_of_value(call, f) };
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
        let f = match self.qualifier_view(d.qual, (d.prefix, &d.syms), &d.name, pt, d.ctx) {
            Some(view) => {
                self.late_views.forced.insert(call.fun, (d.qual, view));
                self.typed(call.fun, pt, call.fun_ctx)
            }
            None => f,
        };
        self.typed_call(call, f)
    }
}
