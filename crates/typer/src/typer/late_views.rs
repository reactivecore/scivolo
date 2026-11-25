// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Views on the qualifier of a call tried after the call failed (dotty's `typedApply` with
//! `tryWithImplicitOnQualifier` as the fallback of `tryEither`).

use super::implicits::{QualifierView, Snapshot};
use super::protos::FunProto;
use super::unique_names::UniqueMark;
use super::{Pt, Typer};
use crate::constraint::attempt::Attempt;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{NodeId, Span};
use syntax::diag::Level;
use syntax::names::FreshCounters;
use tasty::{SymbolId, TypeId};

/// The selections whose qualifier view waits for their call to fail, and those retyped with one.
#[derive(Default)]
pub struct LateViews {
    calls: FxHashSet<NodeId>,
    deferred: FxHashMap<NodeId, Deferred>,
    forced: FxHashMap<NodeId, (TNodeId, QualifierView)>,
}

/// A selection `qual.name` of one member `sym` as seen from `prefix`, called with arguments.
pub struct Deferred {
    qual: TNodeId,
    prefix: TypeId,
    sym: SymbolId,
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
}

/// The state before a call is typed, restored if it fails (dotty's `TyperState` of `tryEither`).
struct CallTrial {
    diags: usize,
    unsupported: Option<(Span, String)>,
    constraint: Attempt,
    dictionary: Snapshot,
    uniques: UniqueMark,
    counters: FreshCounters,
    proto: FunProto,
    fresh: Vec<NodeId>,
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
    /// Gives the qualifier view of selection `qual.name` of `sym`, a member of `prefix`, that
    /// waits for the call to the arguments of `pt` to fail; `None` if `qualifier_view` would try
    /// none.
    pub fn deferred_view(
        &mut self,
        (qual, prefix): (TNodeId, TypeId),
        sym: SymbolId,
        name: &str,
        pt: Pt,
        ctx: Ctx,
    ) -> Option<Deferred> {
        let Pt::Fun(proto) = pt else { return None };
        self.viewed_args((prefix, &[sym]), name, proto, ctx)?;
        Some(Deferred { qual, prefix, sym, name: name.to_owned(), ctx })
    }

    /// Types `fun`, the function of a call, with expected type `pt`, a selection's qualifier
    /// view deferred until the call fails.
    pub fn typed_callee(&mut self, fun: NodeId, pt: Pt, ctx: Ctx) -> TNodeId {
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
    /// a view applies (dotty's `tryWithImplicitOnQualifier`).
    pub fn call_or_viewed(&mut self, call: Call, f: TNodeId) -> TNodeId {
        let Some(d) = self.late_views.deferred.remove(&call.fun) else { return self.typed_call(call, f) };
        let trial = CallTrial::start(self, call.proto);
        let tree = self.typed_call(call, f);
        if !trial.failed(self, tree) {
            return tree;
        }
        trial.undo(self, call.proto);

        let pt = Pt::Fun(call.proto);
        let f = match self.qualifier_view(d.qual, (d.prefix, &[d.sym]), &d.name, pt, d.ctx) {
            Some(view) => {
                self.late_views.forced.insert(call.fun, (d.qual, view));
                self.typed(call.fun, pt, call.fun_ctx)
            }
            None => f,
        };
        self.typed_call(call, f)
    }
}

impl CallTrial {
    fn start(t: &mut Typer<'_>, proto: usize) -> Self {
        let p = &t.protos[proto];
        let args: Vec<NodeId> = p.args.iter().chain(p.dual.iter().flatten()).copied().collect();
        let fresh = t.undefined_trees(&args);
        CallTrial {
            diags: t.diags.items.len(),
            unsupported: t.unsupported.clone(),
            constraint: t.constraint.attempt(),
            dictionary: t.history.snapshot(),
            uniques: t.syms.uniques.mark(),
            counters: t.fresh.counters(),
            proto: t.protos[proto].clone(),
            fresh,
        }
    }

    /// Whether typing the call reported an error or a refusal, or gave an erroneous `call`.
    fn failed(&self, t: &mut Typer<'_>, call: TNodeId) -> bool {
        t.diags.items[self.diags.min(t.diags.items.len())..].iter().any(|d| d.level == Level::Error)
            || t.unsupported != self.unsupported
            || t.is_error(call)
    }

    /// Undoes what typing the call did, the definitions entered under its arguments forgotten.
    fn undo(self, t: &mut Typer<'_>, proto: usize) {
        t.retract_diags(self.diags);
        t.constraint.abandon(self.constraint);
        t.restore_unsupported(self.unsupported);
        t.history.restore(self.dictionary);
        t.syms.uniques.rollback(self.uniques);
        t.fresh.reset_counters(self.counters);
        t.protos[proto] = self.proto;
        t.forget_definitions(self.fresh);
    }
}
