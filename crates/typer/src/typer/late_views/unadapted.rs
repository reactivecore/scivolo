// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The arguments of a call of one method typed against their parameter types before they are
//! adapted to them, kept if the call fails (dotty's `FunProto.typedArg` with `cacheTypedArg`).

use super::super::{Typer, trial::Trial};
use super::mark::CallMark;
use super::trial::{CallTrial, TrialArgs};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{NodeId, Tree};
use tasty::TypeId;

/// The arguments of a call of one method typed while the call is tried, in the order they were
/// typed, each as it was before its adaptation: the state before the first and before the last's
/// adaptation, how many definition trees were entered then, and whether constraints changed
/// between them; closed once an argument's adaptation failed, the arguments after it not
/// kept (dotty caches no argument typed while an error is pending); broken once an argument
/// reported an error or a refusal, or changed more than constraints after the one before.
#[derive(Default)]
pub struct Unadapted {
    first: Option<CallMark>,
    last: Option<CallMark>,
    typed: Vec<(NodeId, TNodeId)>,
    entered: usize,
    gaps: bool,
    closed: bool,
    broken: bool,
}

/// An argument typed before its adaptation: the argument, its tree, the state then, and how many
/// definition trees were entered then.
pub struct Captured {
    arg: NodeId,
    tree: TNodeId,
    mark: CallMark,
    entered: usize,
}

impl CallTrial {
    /// Like `start_keeping_args`, for a call of one method: keeps its arguments typed before their
    /// adaptation if the call fails, provided typing them is the first change of the trial and
    /// reports at most warnings.
    pub fn start_keeping_unadapted(t: &mut Typer<'_>, proto: usize) -> Self {
        let p = &t.protos[proto];
        if p.dual.is_none() && p.typed.is_none() {
            t.late_views.unadapted.insert(proto, Unadapted::default());
        }
        Self::start_keeping_args(t, proto)
    }
}

impl Unadapted {
    /// Gives those of `args`, the arguments of the call that failed, that it kept; `None` if it
    /// typed others, their tuple or the elements of one.
    pub fn finished(self, args: &[NodeId]) -> Option<TrialArgs> {
        let (Some(before), Some(after)) = (self.first, self.last) else { return None };
        if self.broken || !self.typed.iter().all(|(a, _)| args.contains(a)) {
            return None;
        }
        let kept = |a: &NodeId| self.typed.iter().find(|(b, _)| a == b).map(|&(_, t)| t);
        let typed = args.iter().map(kept).collect();
        Some(TrialArgs { before, after, typed, entered: self.entered, gaps: self.gaps })
    }
}

impl Typer<'_> {
    /// Types `a`, an argument of `proto`, against its parameter type `formal` as
    /// `arg_against` does with `pre`, `a` typed before if any, and records how `a` fared; if `a`
    /// is not typed yet and `start_keeping_unadapted` keeps the arguments of `proto`, records `a`
    /// typed before its adaptation, also for a by-name parameter; a method not applied yet stays
    /// one, as `ident` of `a.f(ident)`, which fits `Int => Int` in a view's `f` after `f(b: Boolean)`,
    /// but one with a leading implicit clause that is not found is not recorded, nor is a function
    /// literal that does not fit `formal`, which dotty adapts as it types it
    /// (`typedFunctionValue`); the value of a named argument is recorded as adapted.
    pub fn trial_arg_against(
        &mut self,
        proto: usize,
        (a, pre): (NodeId, Option<TNodeId>),
        formal: TypeId,
        ctx: Ctx,
    ) -> TNodeId {
        let before = Trial::start(self);
        let arg = self.unadapted_arg_against(proto, (a, pre), formal, ctx);
        self.note_typed_arg((proto, a), before);
        arg
    }

    /// Types `a` as `trial_arg_against` does, without recording how it fared.
    fn unadapted_arg_against(
        &mut self,
        proto: usize,
        (a, pre): (NodeId, Option<TNodeId>),
        formal: TypeId,
        ctx: Ctx,
    ) -> TNodeId {
        if pre.is_some() {
            return self.arg_against(a, pre, formal, ctx);
        }
        let before = CallMark::take(self);
        let last = self.late_views.unadapted.get(&proto).and_then(|u| u.last.as_ref());
        let closes = last.is_some_and(|last| before.failed_since(last, self));
        let Some(u) = self.late_views.unadapted.get_mut(&proto).filter(|u| !u.broken && !u.closed) else {
            return self.arg_against(a, None, formal, ctx);
        };
        if closes {
            u.closed = true;
            return self.arg_against(a, None, formal, ctx);
        }

        let value = match *self.ast.tree(a) {
            Tree::NamedArg { arg, .. } => arg,
            _ => a,
        };
        self.late_views.capture = Some(value);
        let arg = self.arg_against(a, None, formal, ctx);
        self.late_views.capture = None;
        let overloaded = self.late_views.is_overloaded(a);
        let erred = before.state.reports.failed(self);
        let captured = self.kept_capture((proto, a), (value, arg), &before);

        let unerred = captured.as_ref().is_some_and(|c| c.mark.only_warns_since(&before, self));
        let Some(u) = self.late_views.unadapted.get_mut(&proto) else { return arg };
        let follows = u.last.as_ref().is_none_or(|last| before.is_same_but_constraint(last));
        match captured {
            Some(c) if c.arg == value && follows && unerred => {
                u.gaps |= u.last.as_ref().is_some_and(|last| before.constrained_since(last));
                u.first.get_or_insert(before);
                if !overloaded {
                    u.typed.push((a, c.tree));
                }
                u.last = Some(c.mark);
                u.entered = c.entered;
            }
            _ if erred => u.closed = true,
            _ => u.broken = true,
        }
        arg
    }

    /// Gives the record of argument `a` of `proto`, typed as `arg` since `before`, with the value
    /// `value`, if dotty keeps it: that of a named argument as adapted; none if a function value,
    /// a named argument or an argument that takes implicits first failed, the latter recorded
    /// where it failed for these only.
    fn kept_capture(
        &mut self,
        (proto, a): (usize, NodeId),
        (value, arg): (NodeId, TNodeId),
        before: &CallMark,
    ) -> Option<Captured> {
        let captured = self.late_views.captured.take();
        let erred = before.state.reports.failed(self);
        if value != a {
            return (!erred).then(|| self.captured_value(value, arg));
        }
        if !erred {
            return captured;
        }

        let captured = captured?;
        if self.takes_implicits_first(captured.tree) {
            if captured.mark.reports_nothing_since(before) {
                self.note_lacks_implicit(proto, a);
            }
            return None;
        }
        let function = matches!(self.ast.tree(a), Tree::Function { .. } | Tree::Match { selector: None, .. });
        (!function).then_some(captured)
    }

    /// Records `value`, the value of a named argument typed as `named`, as adapted, which dotty
    /// keeps (`typedNamedArg`): `x = 5` against a `Long` as a `Long`.
    fn captured_value(&mut self, value: NodeId, named: TNodeId) -> Captured {
        let tree = match *self.tpd.tree(named) {
            T::NamedArg { arg, .. } => arg,
            _ => named,
        };
        Captured { arg: value, tree, mark: CallMark::take(self), entered: self.syms.entered() }
    }

    /// Tells whether typing `id` is to record it before its adaptation, as an argument of a call
    /// that is tried, and stops that for the trees typed under it.
    pub fn unadapted_capture(&mut self, id: NodeId) -> bool {
        self.late_views.capture.take_if(|a| *a == id).is_some()
    }

    /// Records `tree`, argument `arg` of a call whose trial keeps it, typed before its adaptation.
    pub fn capture_unadapted(&mut self, arg: NodeId, tree: TNodeId) {
        let entered = self.syms.entered();
        self.late_views.captured = Some(Captured { arg, tree, mark: CallMark::take(self), entered });
    }
}
