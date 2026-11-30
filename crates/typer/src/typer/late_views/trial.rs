// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TyperState.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The typer's state before a call is typed, restored if the call fails.

use super::super::{
    Typer, implicits::Snapshot, protos::FunProto, report::RefusalMark, unique_names::UniqueMark,
};
use crate::constraint::attempt::Attempt;
use crate::tpd::TNodeId;
use syntax::{ast::NodeId, diag::Level, names::FreshCounters};

/// The state before a call to the arguments of a prototype is typed (dotty's `TyperState` of
/// `tryEither`).
pub struct CallTrial {
    state: TyperMark,
    proto: FunProto,
    fresh: Vec<NodeId>,
}

/// The parts of the typer's state that typing a call changes and a failed call restores.
#[derive(Clone)]
pub struct TyperMark {
    diags: usize,
    unsupported: RefusalMark,
    constraint: Attempt,
    dictionary: Snapshot,
    uniques: UniqueMark,
    counters: FreshCounters,
}

/// The arguments of a call typed while it was tried: the states around, the trees under them
/// that typing defined nothing for, and whether constraints changed between them.
pub struct TrialArgs {
    pub before: TyperMark,
    pub after: TyperMark,
    pub typed: Vec<Option<TNodeId>>,
    pub fresh: Vec<NodeId>,
    pub gaps: bool,
}

impl CallTrial {
    /// Records the state before the call to the arguments of `proto` is typed.
    pub fn start(t: &mut Typer<'_>, proto: usize) -> Self {
        let p = &t.protos[proto];
        let args: Vec<NodeId> = p.args.iter().chain(p.dual.iter().flatten()).copied().collect();
        let fresh = t.undefined_trees(&args);
        CallTrial { state: TyperMark::take(t), proto: t.protos[proto].clone(), fresh }
    }

    /// Like `start`, and keeps the arguments of `proto` typed if the call fails, provided typing
    /// them is the first change of the trial and reports nothing (dotty's `FunProto.typedArgs`
    /// typed in the prototype's `TyperState`, outside `tryEither`).
    pub fn start_keeping_args(t: &mut Typer<'_>, proto: usize) -> Self {
        t.forget_typed_args(proto);
        t.late_views.trials.insert(proto, None);
        Self::start(t, proto)
    }

    /// Tells whether typing the call reported an error or a refusal, or gave an erroneous `call`.
    pub fn failed(&self, t: &mut Typer<'_>, call: TNodeId) -> bool {
        let diags = self.state.diags;
        t.diags.items[diags.min(t.diags.items.len())..].iter().any(|d| d.level == Level::Error)
            || t.unsupported != self.state.unsupported.recorded
            || t.is_error(call)
    }

    /// Tells whether typing the call was refused (`Typer::refused_since`), so is kept.
    pub fn refused(&self, t: &Typer<'_>) -> bool {
        t.refused_since(&self.state.unsupported)
    }

    /// Ends the trial of a call that did not fail or was refused.
    pub fn succeed(self, t: &mut Typer<'_>, proto: usize) {
        t.late_views.trials.remove(&proto);
        t.late_views.unadapted.remove(&proto);
        t.forget_typed_args(proto);
    }

    /// Undoes what typing the call to the arguments of `proto` did, the definitions entered
    /// under them forgotten; if `start_keeping_args` or `start_keeping_unadapted` began the trial
    /// and typing the arguments was its first change, only what came after that; if constraints
    /// changed before or between them, as for `id(a.f(5, "s"))`, all the trial's constraints but
    /// the instances its variables got (dotty keeps the arguments, drops the trial's constraint).
    pub fn undo(self, t: &mut Typer<'_>, proto: usize) {
        let unadapted = t.late_views.unadapted.remove(&proto).and_then(|u| u.finished(&self.proto.args));
        let kept = t.late_views.trials.remove(&proto).flatten();
        let args = unadapted.or(kept).filter(|a| a.before.is_same_but_constraint(&self.state));
        let Some(args) = args.filter(|a| self.keeps_constraint(t, a)) else {
            self.state.restore(t);
            t.protos[proto] = self.proto;
            t.forget_definitions(self.fresh);
            return;
        };
        TyperMark { constraint: t.constraint.attempt(), ..args.after }.restore(t);
        t.protos[proto] = FunProto { typed: Some(args.typed), ..self.proto };
        t.forget_definitions(args.fresh);
        t.late_views.kept.insert(proto);
    }

    /// Takes the constraint back to after `args` and tells whether they may be kept: if
    /// constraints changed before or between them, their trees mention no variable left open by
    /// the trial or changed by them, and, with changes between, none is a method not applied yet.
    fn keeps_constraint(&self, t: &mut Typer<'_>, args: &TrialArgs) -> bool {
        let (trial, before, after) = (self.state.constraint, args.before.constraint, args.after.constraint);
        t.constraint.abandon(after);
        if !args.gaps && before == trial {
            return true;
        }
        let Some(changed) = t.constraint.older_vars_changed(trial, (before, after)) else { return false };
        let typed = args.typed.iter().flatten();
        if typed.clone().any(|&a| t.mentions_vars_since((trial, &changed), a))
            || args.gaps && typed.clone().any(|&a| t.is_method_typed(a))
        {
            return false;
        }
        t.constraint.keep_instances((trial, after));
        t.constraint.abandon(trial);
        true
    }
}

impl Typer<'_> {
    /// Types the arguments of `proto` with `f`; while a trial that keeps them is open for
    /// `proto`, records the state around it if `f` types them and reports nothing.
    pub fn trial_typed_args(
        &mut self,
        proto: usize,
        f: impl FnOnce(&mut Self) -> Result<Vec<Option<TNodeId>>, &'static str>,
    ) -> Result<Vec<Option<TNodeId>>, &'static str> {
        if !self.late_views.trials.contains_key(&proto) {
            return f(self);
        }
        let before = TyperMark::take(self);
        let typed = f(self)?;
        let after = TyperMark::take(self);
        if after.reports_nothing_since(&before) {
            let p = &self.protos[proto];
            let args: Vec<NodeId> = p.args.iter().chain(p.dual.iter().flatten()).copied().collect();
            let fresh = self.undefined_trees(&args);
            let args = TrialArgs { before, after, typed: typed.clone(), fresh, gaps: false };
            self.late_views.trials.insert(proto, Some(args));
        }
        Ok(typed)
    }

    /// Gives the arguments of `proto` typed by a failed call to them and kept, if `args` are all
    /// of them and all are typed (dotty's cached `FunProto.typedArgs`).
    pub fn kept_typed_args(&self, proto: usize, args: &[NodeId]) -> Option<Vec<TNodeId>> {
        let p = &self.protos[proto];
        if !self.late_views.kept.contains(&proto) || args != p.args {
            return None;
        }
        p.typed.as_ref()?.iter().copied().collect()
    }
}

impl TyperMark {
    /// Records the typer's current state.
    pub fn take(t: &Typer<'_>) -> Self {
        TyperMark {
            diags: t.diags.items.len(),
            unsupported: t.refusal_mark(),
            constraint: t.constraint.attempt(),
            dictionary: t.history.snapshot(),
            uniques: t.syms.uniques.mark(),
            counters: t.fresh.counters(),
        }
    }

    fn restore(self, t: &mut Typer<'_>) {
        t.retract_diags(self.diags);
        t.constraint.abandon(self.constraint);
        t.restore_unsupported(self.unsupported);
        t.history.restore(self.dictionary);
        t.syms.uniques.rollback(self.uniques);
        t.fresh.reset_counters(self.counters);
    }

    /// Tells whether nothing was reported or refused between `before` and `self`.
    pub fn reports_nothing_since(&self, before: &TyperMark) -> bool {
        self.diags == before.diags && self.unsupported == before.unsupported
    }

    /// Tells whether constraints changed between `before` and `self`.
    pub fn constrained_since(&self, before: &TyperMark) -> bool {
        self.constraint != before.constraint
    }

    /// Tells whether nothing a trial undoes but constraints changed between `self` and `other`.
    pub fn is_same_but_constraint(&self, other: &TyperMark) -> bool {
        let lazies = |m: &TyperMark| -> Vec<_> {
            m.dictionary.0.iter().map(|l| (l.tpe, l.number, l.rhs, l.refs.len())).collect()
        };
        self.diags == other.diags
            && self.unsupported == other.unsupported
            && self.dictionary.1 == other.dictionary.1
            && lazies(self) == lazies(other)
            && self.uniques == other.uniques
            && self.counters.is_copy_of(&other.counters)
    }
}
