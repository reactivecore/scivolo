// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The arguments of a call of one method typed against their parameter types before they are
//! adapted to them, kept if the call fails (dotty's `FunProto.typedArg` with `cacheTypedArg`).

use super::super::{Pt, Typer, trial::Trial};
use super::mark::CallMark;
use super::trial::{CallTrial, TrialArgs};
use crate::constraint::attempt::Attempt;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, Tree};
use tasty::{Type, TypeId, TypeVars, VarId};

/// The arguments of a call of one method typed while the call is tried, in their order, each as
/// it was before its adaptation: the state before the first and before the last's adaptation,
/// the trees under the arguments that typing defined nothing for then, and whether constraints
/// changed between them; closed once an argument's adaptation failed, the arguments after it not
/// kept (dotty caches no argument typed while an error is pending); broken once an argument
/// reported something, changed more than constraints after the one before, or was typed
/// otherwise.
#[derive(Default)]
pub struct Unadapted {
    first: Option<CallMark>,
    last: Option<CallMark>,
    typed: Vec<(NodeId, TNodeId)>,
    fresh: Vec<NodeId>,
    gaps: bool,
    closed: bool,
    broken: bool,
}

/// An argument typed before its adaptation: the argument, its tree, the state then, and the
/// trees under the call's arguments that define nothing yet.
pub struct Captured {
    arg: NodeId,
    tree: TNodeId,
    mark: CallMark,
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
    /// Gives the arguments kept by the failed call, if they are `args`, all its arguments, or
    /// their first ones before the record closed.
    pub fn finished(self, args: &[NodeId]) -> Option<TrialArgs> {
        let (Some(before), Some(after)) = (self.first, self.last) else { return None };
        let n = self.typed.len();
        let prefix = n <= args.len() && self.typed.iter().map(|&(a, _)| a).eq(args[..n].iter().copied());
        if self.broken || !prefix || !self.closed && n != args.len() {
            return None;
        }
        let kept = self.typed.into_iter().map(|(_, t)| Some(t));
        let typed = kept.chain(std::iter::repeat_n(None, args.len() - n)).collect();
        Some(TrialArgs { before, after, typed, fresh: self.fresh, gaps: self.gaps })
    }
}

impl Typer<'_> {
    /// Types `a`, positional argument `i` of `proto`, against its parameter type `formal` as
    /// `arg_against` does with `pre`, `a` typed before if any, and records how `a` fared; if `a`
    /// is not typed yet and `start_keeping_unadapted` keeps the arguments of `proto`, records `a`
    /// typed before its adaptation, also for a by-name parameter; a method not applied yet stays
    /// one, as `ident` of `a.f(ident)`, which fits `Int => Int` in a view's `f` after `f(b: Boolean)`,
    /// but one with a leading implicit clause is not recorded.
    pub fn trial_arg_against(
        &mut self,
        (proto, i): (usize, usize),
        (a, pre): (NodeId, Option<TNodeId>),
        formal: TypeId,
        ctx: Ctx,
    ) -> TNodeId {
        let before = Trial::start(self);
        let arg = self.unadapted_arg_against((proto, i), (a, pre), formal, ctx);
        self.note_typed_arg((proto, a), before);
        arg
    }

    /// Types `a` as `trial_arg_against` does, without recording how it fared.
    fn unadapted_arg_against(
        &mut self,
        (proto, i): (usize, usize),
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
        if i != u.typed.len() || matches!(self.ast.tree(a), Tree::NamedArg { .. }) {
            u.broken = true;
            return self.arg_against(a, None, formal, ctx);
        }
        if closes {
            u.closed = true;
            return self.arg_against(a, None, formal, ctx);
        }

        self.late_views.capture = Some((a, proto));
        let arg = self.typed(a, Pt::Type(formal), ctx);
        self.late_views.capture = None;
        let captured = self.late_views.captured.take();
        let captured = captured.filter(|c| !self.takes_implicits_first(c.tree));

        let Some(u) = self.late_views.unadapted.get_mut(&proto) else { return arg };
        let follows = u.last.as_ref().is_none_or(|last| before.is_same_but_constraint(last));
        match captured {
            Some(c) if c.arg == a && follows && c.mark.reports_nothing_since(&before) => {
                u.gaps |= u.last.as_ref().is_some_and(|last| before.constrained_since(last));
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
        self.late_views.captured = Some(Captured { arg, tree, mark: CallMark::take(self), fresh });
    }

    /// Tells whether the type of `tree` or of a tree under it mentions, also through instances, a
    /// variable made since `a` and not instantiated, or one of `changed`.
    pub fn mentions_vars_since(&mut self, (a, changed): (Attempt, &[VarId]), tree: TNodeId) -> bool {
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

    /// Tells whether `tree` is a method or polymorphic method not applied yet, as `sym.name` of a
    /// `def name(using Context): Name` before its adaptation applies it.
    pub fn is_method_typed(&mut self, tree: TNodeId) -> bool {
        let tpe = self.zonk(self.tpd.tpe(tree));
        let info = self.method_info(tpe).unwrap_or(tpe);
        matches!(self.u.ty(info), Type::Method { .. } | Type::Poly { .. })
    }

    /// Tells whether `tree` is a method not applied yet whose first clause is an implicit one.
    fn takes_implicits_first(&mut self, tree: TNodeId) -> bool {
        let tpe = self.zonk(self.tpd.tpe(tree));
        let info = self.method_info(tpe).unwrap_or(tpe);
        let info = self.u.strip_poly(info);
        self.u.method(info).is_some_and(|m| m.implicit)
    }

    /// Tells whether `tree` is a method not applied yet, as `is_method_typed`, but not one of a
    /// single empty parameter list, as the Java method `s.length` that adaptation applies to `()`.
    pub fn is_method_with_params_typed(&mut self, tree: TNodeId) -> bool {
        let tpe = self.zonk(self.tpd.tpe(tree));
        self.empty_method_result(tpe).is_none() && self.is_method_typed(tree)
    }

    /// Gives the result type of `tpe` if it is a method of a single empty parameter list, the
    /// type of a reference to it applied to `()`.
    pub fn empty_method_result(&mut self, tpe: TypeId) -> Option<TypeId> {
        let info = self.method_info(tpe).unwrap_or(tpe);
        let m = self.u.method(info).filter(|m| m.params.is_empty() && !m.implicit && !m.contextual)?;
        let result = m.result;
        self.u.method(result).is_none().then_some(result)
    }
}
