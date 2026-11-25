// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TyperState.scala
//! The typer's state before a call is typed, restored if the call fails.

use super::super::Typer;
use super::super::implicits::Snapshot;
use super::super::protos::FunProto;
use super::super::unique_names::UniqueMark;
use crate::constraint::attempt::Attempt;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, Span};
use syntax::diag::Level;
use syntax::names::FreshCounters;

/// The state before a call to the arguments of a prototype is typed (dotty's `TyperState` of
/// `tryEither`).
pub struct CallTrial {
    diags: usize,
    unsupported: Option<(Span, String)>,
    constraint: Attempt,
    dictionary: Snapshot,
    uniques: UniqueMark,
    counters: FreshCounters,
    proto: FunProto,
    fresh: Vec<NodeId>,
}

impl CallTrial {
    /// Records the state before the call to the arguments of `proto` is typed.
    pub fn start(t: &mut Typer<'_>, proto: usize) -> Self {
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

    /// Tells whether typing the call reported an error or a refusal, or gave an erroneous `call`.
    pub fn failed(&self, t: &mut Typer<'_>, call: TNodeId) -> bool {
        t.diags.items[self.diags.min(t.diags.items.len())..].iter().any(|d| d.level == Level::Error)
            || t.unsupported != self.unsupported
            || t.is_error(call)
    }

    /// Undoes what typing the call to the arguments of `proto` did, the definitions entered
    /// under them forgotten.
    pub fn undo(self, t: &mut Typer<'_>, proto: usize) {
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
