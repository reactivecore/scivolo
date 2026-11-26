// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The arguments of a call of one method typed against their parameter types before they are
//! adapted to them, kept if the call fails (dotty's `FunProto.typedArg` with `cacheTypedArg`).

use super::super::{Pt, Typer};
use super::trial::{CallTrial, TrialArgs, TyperMark};
use crate::constraint::attempt::Attempt;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, Tree};
use tasty::TypeId;

/// The arguments of a call of one method typed while the call is tried, in their order, each as
/// it was before its adaptation: the state before the first and before the last's adaptation,
/// and the trees under the arguments that typing defined nothing for then; broken once an
/// argument reported something, changed the state after the one before, or was typed otherwise.
#[derive(Default)]
pub struct Unadapted {
    first: Option<TyperMark>,
    last: Option<TyperMark>,
    typed: Vec<(NodeId, TNodeId)>,
    fresh: Vec<NodeId>,
    broken: bool,
}

/// An argument typed before its adaptation: the argument, its tree, the state then, and the
/// trees under the call's arguments that define nothing yet.
pub struct Captured {
    arg: NodeId,
    tree: TNodeId,
    mark: TyperMark,
    fresh: Vec<NodeId>,
}

impl CallTrial {
    /// Like `start_keeping_args`, for a call of one method: keeps its arguments typed before their
    /// adaptation if the call fails, provided none is a function literal and typing them is the
    /// first change of the trial and reports nothing.
    pub fn start_keeping_unadapted(t: &mut Typer<'_>, proto: usize) -> Self {
        let p = &t.protos[proto];
        if p.dual.is_none() && p.typed.is_none() && t.args_keepable(proto) {
            t.late_views.unadapted.insert(proto, Unadapted::default());
        }
        Self::start_keeping_args(t, proto)
    }
}

impl Unadapted {
    /// Gives the arguments kept by the failed call, if they are `args`, all its arguments.
    pub fn finished(self, args: &[NodeId]) -> Option<TrialArgs> {
        let (Some(before), Some(after)) = (self.first, self.last) else { return None };
        if self.broken || !self.typed.iter().map(|&(a, _)| a).eq(args.iter().copied()) {
            return None;
        }
        let typed = self.typed.into_iter().map(|(_, t)| Some(t)).collect();
        Some(TrialArgs { before, after, typed, fresh: self.fresh })
    }
}

impl Typer<'_> {
    /// Types `a`, positional argument `i` of `proto`, against its parameter type `formal` as
    /// `arg_against` does with `pre`, `a` typed before if any, and records how `a` fared; if `a` is not typed yet, is taken by value, and
    /// `start_keeping_unadapted` keeps the arguments of `proto`, records `a` typed before its
    /// adaptation.
    pub fn trial_arg_against(
        &mut self,
        (proto, i): (usize, usize),
        by_name: bool,
        (a, pre): (NodeId, Option<TNodeId>),
        formal: TypeId,
        ctx: Ctx,
    ) -> TNodeId {
        let before = self.arg_reports();
        let arg = self.unadapted_arg_against((proto, i), by_name, (a, pre), formal, ctx);
        self.note_typed_arg((proto, a), before);
        arg
    }

    /// Types `a` as `trial_arg_against` does, without recording how it fared.
    fn unadapted_arg_against(
        &mut self,
        (proto, i): (usize, usize),
        by_name: bool,
        (a, pre): (NodeId, Option<TNodeId>),
        formal: TypeId,
        ctx: Ctx,
    ) -> TNodeId {
        if by_name || pre.is_some() {
            return self.arg_against(a, pre, formal, ctx);
        }
        let Some(u) = self.late_views.unadapted.get_mut(&proto).filter(|u| !u.broken) else {
            return self.arg_against(a, None, formal, ctx);
        };
        if i != u.typed.len() || matches!(self.ast.tree(a), Tree::NamedArg { .. }) {
            u.broken = true;
            return self.arg_against(a, None, formal, ctx);
        }

        let before = TyperMark::take(self);
        self.late_views.capture = Some((a, proto));
        let arg = self.typed(a, Pt::Type(formal), ctx);
        self.late_views.capture = None;
        let captured = self.late_views.captured.take();

        let Some(u) = self.late_views.unadapted.get_mut(&proto) else { return arg };
        let follows = u.last.as_ref().is_none_or(|last| before.is_same(last));
        match captured {
            Some(c) if c.arg == a && follows && c.mark.reports_nothing_since(&before) => {
                u.first.get_or_insert(before);
                u.typed.push((a, c.tree));
                u.last = Some(c.mark);
                u.fresh = c.fresh;
            }
            _ => u.broken = true,
        }
        arg
    }

    /// Gives the prototype whose trial records argument `id` typed before its adaptation, if
    /// typing `id` is to record it, and stops that for the trees typed under it.
    pub fn unadapted_capture(&mut self, id: NodeId) -> Option<usize> {
        self.late_views.capture.take_if(|&mut (a, _)| a == id).map(|(_, proto)| proto)
    }

    /// Records `tree`, argument `arg` of `proto` a trial keeps, typed before its adaptation.
    pub fn capture_unadapted(&mut self, (arg, tree): (NodeId, TNodeId), proto: usize) {
        let fresh = self.undefined_trees(&self.protos[proto].args);
        self.late_views.captured = Some(Captured { arg, tree, mark: TyperMark::take(self), fresh });
    }

    /// Tells whether the type of `tree` or of a tree under it mentions a variable made since `a`.
    pub fn mentions_vars_since(&mut self, a: Attempt, tree: TNodeId) -> bool {
        let types = self.tpd.fold(Vec::new(), tree, &mut |mut v, n| {
            v.extend(self.tpd.get(n).tpe);
            v
        });
        let mut found = false;
        for tpe in types {
            self.u.map_type(tpe, &mut |u, part| {
                found |= u.var(part).is_some_and(|v| self.constraint.made_since(a, v));
                None
            });
        }
        found
    }
}
