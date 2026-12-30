// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The arguments of a call of one method typed against their parameter types before they are
//! adapted to them, kept if the call fails (dotty's `FunProto.typedArg` with `cacheTypedArg`).

use super::super::{Typer, trial::Trial};
use super::mark::CallMark;
use super::trial::{CallTrial, TrialArgs};
use crate::constraint::attempt::Attempt;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, Tree};
use tasty::{Type, TypeId, TypeVars, VarId};

/// The arguments of a call of one method typed while the call is tried, in the order they were
/// typed, each as it was before its adaptation: the state before the first and before the last's
/// adaptation, how many definition trees were entered then, and whether constraints changed
/// between them; closed once an argument's adaptation failed, the arguments after it not
/// kept (dotty caches no argument typed while an error is pending); broken once an argument
/// reported something, or changed more than constraints after the one before.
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
    /// reports nothing.
    pub fn start_keeping_unadapted(t: &mut Typer<'_>, proto: usize) -> Self {
        let p = &t.protos[proto];
        if p.dual.is_none() && p.typed.is_none() {
            t.late_views.unadapted.insert(proto, Unadapted::default());
        }
        Self::start_keeping_args(t, proto)
    }
}

impl Unadapted {
    /// Gives those of `args`, the arguments of the call that failed, that it kept.
    pub fn finished(self, args: &[NodeId]) -> Option<TrialArgs> {
        let (Some(before), Some(after)) = (self.first, self.last) else { return None };
        if self.broken {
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
    /// but one with a leading implicit clause is not recorded.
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
        let mut captured = self.late_views.captured.take();
        let overloaded = self.late_views.is_overloaded(a);
        let erred = before.state.reports.failed(self);
        if captured.as_ref().is_some_and(|c| self.takes_implicits_first(c.tree)) {
            let clean = captured.take().is_some_and(|c| c.mark.reports_nothing_since(&before));
            if erred && clean && value == a {
                self.note_lacks_implicit(proto, a);
            }
        }

        let Some(u) = self.late_views.unadapted.get_mut(&proto) else { return arg };
        let follows = u.last.as_ref().is_none_or(|last| before.is_same_but_constraint(last));
        match captured {
            Some(c) if c.arg == value && follows && c.mark.reports_nothing_since(&before) => {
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
