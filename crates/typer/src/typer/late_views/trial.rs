// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TyperState.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The typer's state before a call is typed, restored if the call fails.

use super::super::{Refusal, Typer, protos::FunProto};
use super::mark::CallMark;
use crate::constraint::attempt::Attempt;
use crate::tpd::TNodeId;
use syntax::ast::NodeId;
use tasty::{TypeVars, VarId};

/// The state before a call to the arguments of a prototype is typed (dotty's `TyperState` of
/// `tryEither`), and how many definition trees were entered then.
pub struct CallTrial {
    mark: CallMark,
    proto: FunProto,
    entered: usize,
}

/// The arguments of a call typed while it was tried: the states around, how many definition trees
/// were entered after them, and whether constraints changed between them; an argument not kept is
/// `None`, typed again by the call that follows.
pub struct TrialArgs {
    pub before: CallMark,
    pub after: CallMark,
    pub typed: Vec<Option<TNodeId>>,
    pub entered: usize,
    pub gaps: bool,
}

impl CallTrial {
    /// Records the state before the call to the arguments of `proto` is typed.
    pub fn start(t: &mut Typer<'_>, proto: usize) -> Self {
        CallTrial { mark: CallMark::take(t), proto: t.protos[proto].clone(), entered: t.syms.entered() }
    }

    /// Like `start`, and keeps the arguments of `proto` typed if the call fails, provided typing
    /// them is the first change of the trial and reports at most warnings (dotty's `FunProto.typedArgs`
    /// typed in the prototype's `TyperState`, outside `tryEither`).
    pub fn start_keeping_args(t: &mut Typer<'_>, proto: usize) -> Self {
        t.forget_typed_args(proto);
        t.late_views.trials.insert(proto, None);
        Self::start(t, proto)
    }

    /// Tells whether typing the call reported an error or a refusal, or gave an erroneous `call`.
    pub fn failed(&self, t: &mut Typer<'_>, call: TNodeId) -> bool {
        self.reported(t) || t.is_error(call)
    }

    /// Tells whether an error or a refusal was reported.
    pub fn reported(&self, t: &Typer<'_>) -> bool {
        self.mark.state.reports.failed(t)
    }

    /// Tells whether typing the call was refused (`Trial::refused`), so is kept.
    pub fn refused(&self, t: &Typer<'_>) -> bool {
        self.mark.state.reports.refused(t)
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
    /// Arguments the trial typed as their tuple, or as the elements of one, are not kept.
    pub fn undo(self, t: &mut Typer<'_>, proto: usize) {
        let unadapted = t.late_views.unadapted.remove(&proto).and_then(|u| u.finished(&self.proto.args));
        let kept = t.late_views.trials.remove(&proto).flatten();
        let trees: Vec<NodeId> =
            self.proto.args.iter().chain(self.proto.dual.iter().flatten()).copied().collect();
        let own = |a: &TrialArgs| a.typed.len() == self.proto.args.len();
        let args = unadapted.or(kept).filter(|a| own(a) && a.before.is_same_but_constraint(&self.mark));
        let Some(args) = args.filter(|a| self.keeps_constraint(t, a)) else {
            self.mark.restore(t);
            t.protos[proto] = self.proto;
            t.forget_definitions_since(&trees, self.entered);
            return;
        };
        let mut after = args.after;
        after.state.constraint = t.constraint.attempt();
        after.restore(t);
        t.protos[proto] = FunProto { typed: Some(args.typed), ..self.proto };
        t.forget_definitions_since(&trees, args.entered);
        t.late_views.kept.insert(proto);
    }

    /// Takes the constraint back to after `args` and tells whether they may be kept: if
    /// constraints changed before or between them, their trees mention no variable left open by
    /// the trial or changed by them, and, with changes between, none is a method with parameters
    /// not applied yet, but one that takes implicit ones first.
    fn keeps_constraint(&self, t: &mut Typer<'_>, args: &TrialArgs) -> bool {
        let [trial, before, after] = [&self.mark, &args.before, &args.after].map(|m| m.state.constraint);
        t.constraint.abandon(after);
        if !args.gaps && before == trial {
            return true;
        }
        let Some(changed) = t.constraint.older_vars_changed(trial, (before, after)) else { return false };
        let typed = args.typed.iter().flatten();
        if typed.clone().any(|&a| t.mentions_vars_since((trial, &changed), a))
            || args.gaps
                && typed.clone().any(|&a| t.is_method_with_params_typed(a) && !t.takes_implicits_first(a))
        {
            return false;
        }
        t.constraint.keep_instances((trial, after));
        t.constraint.abandon(trial);
        true
    }
}

impl Typer<'_> {
    /// Types the arguments of `proto` with `f`; while a trial that keeps them is open for `proto`,
    /// records the state around it if `f` types them and reports at most warnings, and whether an
    /// error was reported.
    pub fn trial_typed_args(
        &mut self,
        proto: usize,
        f: impl FnOnce(&mut Self) -> Result<Vec<Option<TNodeId>>, Refusal>,
    ) -> Result<Vec<Option<TNodeId>>, Refusal> {
        if !self.late_views.trials.contains_key(&proto) {
            return f(self);
        }
        let before = CallMark::take(self);
        let typed = f(self);
        self.late_views.pretyping_errs = before.state.reports.erred(self);
        let typed = typed?;
        let after = CallMark::take(self);
        if after.only_warns_since(&before, self) {
            let entered = self.syms.entered();
            let args = TrialArgs { before, after, typed: typed.clone(), entered, gaps: false };
            self.late_views.trials.insert(proto, Some(args));
        }
        Ok(typed)
    }

    /// Tells whether the type of `tree` or of a tree under it mentions, also through instances, a
    /// variable made since `a` and not instantiated, or one of `changed`.
    fn mentions_vars_since(&mut self, (a, changed): (Attempt, &[VarId]), tree: TNodeId) -> bool {
        let mut types: Vec<_> =
            self.tpd.subtrees(tree).into_iter().filter_map(|n| self.tpd.get(n).tpe).collect();
        let (mut seen, mut found) = (Vec::new(), false);
        while let Some(tpe) = types.pop() {
            self.u.map_type(tpe, &mut |u, part| {
                if let Some(v) = u.var(part).filter(|v| !seen.contains(v)) {
                    seen.push(v);
                    match self.constraint.instance(v) {
                        _ if changed.contains(&v) => found = true,
                        Some(inst) => types.push(inst),
                        None => found |= self.constraint.made_since(a, v),
                    }
                }
                None
            });
        }
        found
    }
}
