// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! How the arguments of a call fared when typed against their parameter types, which decides
//! whether a view on the qualifier of the call may type them again (dotty's cache of typed
//! arguments in `FunProto`).

use super::super::implicits::is_plain_arg;
use super::super::{Typer, trial::Trial};
use syntax::ast::{NodeId, Tree};
use tasty::SymbolId;

/// How an argument fared when typed against its parameter type.
#[derive(Clone, Copy)]
pub enum ArgOutcome {
    /// Typed without a report.
    Clean,
    /// Reported an error or refusal, as `"x"` in `Some("x")` for an `Option[Int]`: typed again
    /// against the parameter type of the view's member.
    Erroneous,
    /// Typed without a report, then failed for its implicit arguments, as `sh(new Plain)` for a
    /// `def sh[A](a: A)(using Sh[A])` without a given: dotty keeps it, so reports it once.
    LacksImplicit,
    /// Typed after an argument that failed, as `{ val y = 1; y }` in `a.m(_ + 1, { val y = 1; y })`
    /// for a `def m(x: String, w: Int)`: typed again (`FunProto.cacheTypedArg`).
    AfterFailure,
}

impl Typer<'_> {
    /// Records how argument `a` of `proto`, typed against its parameter type since `before`,
    /// fared: an error or refusal reported since makes it erroneous. Records nothing unless a
    /// trial of the call to `proto` is open.
    pub fn note_typed_arg(&mut self, (proto, a): (usize, NodeId), before: Trial) {
        if !self.late_views.trials.contains_key(&proto) {
            return;
        }
        if self.follows_failed_arg(proto, a) {
            self.late_views.typed_args.insert((proto, a), ArgOutcome::AfterFailure);
        } else if before.failed(self) {
            self.late_views.typed_args.entry((proto, a)).or_insert(ArgOutcome::Erroneous);
        } else {
            self.late_views.typed_args.insert((proto, a), ArgOutcome::Clean);
        }
    }

    /// Tells whether an argument of `proto` other than `a` is recorded as failed.
    fn follows_failed_arg(&self, proto: usize, a: NodeId) -> bool {
        let others = self.protos[proto].args.iter().filter(|&&b| b != a);
        let mut outcomes = others.filter_map(|&b| self.late_views.typed_args.get(&(proto, b)));
        outcomes.any(|o| matches!(o, ArgOutcome::Erroneous | ArgOutcome::LacksImplicit))
    }

    /// Tells whether argument `a` of `proto` is a reference to several alternatives that the call
    /// typed before an argument failed, so that dotty keeps it as such.
    pub fn is_kept_overloaded(&self, proto: usize, a: NodeId) -> bool {
        let outcome = self.late_views.typed_args.get(&(proto, a));
        self.late_views.is_overloaded(a) && !matches!(outcome, Some(ArgOutcome::AfterFailure))
    }

    /// Takes the arguments of `proto` that refer to several alternatives as values if the call is
    /// one of an overloaded method, `members`, as `3.days` in `2 * 3.days` is a `FiniteDuration`:
    /// dotty types them without an expected type to choose the method (`pretypeArgs`).
    pub fn settle_overloaded_args(&mut self, members: &[SymbolId], proto: usize) {
        if members.len() < 2 {
            return;
        }
        for a in &self.protos[proto].args {
            self.late_views.overloaded.remove(a);
        }
    }

    /// Records that argument `a` of `proto` failed only for its implicit arguments.
    pub fn note_lacks_implicit(&mut self, proto: usize, a: NodeId) {
        self.late_views.typed_args.insert((proto, a), ArgOutcome::LacksImplicit);
    }

    /// Tells whether `note_lacks_implicit` recorded argument `a` of `proto`.
    pub fn lacks_implicit(&self, proto: usize, a: NodeId) -> bool {
        matches!(self.late_views.typed_args.get(&(proto, a)), Some(ArgOutcome::LacksImplicit))
    }

    /// Tells whether a view on the qualifier of the call to `proto`, which failed, may type its
    /// arguments again: unless the call kept some typed, each the call typed without a report is
    /// a literal or path, as `{ val v = 5; v }` typed against a `Long` is a `Long` but typed
    /// alone an `Int`.
    pub fn args_retypable(&self, proto: usize) -> bool {
        let kept = self.protos[proto].typed.is_some();
        let plain = |a| match *self.ast.tree(a) {
            Tree::NamedArg { arg, .. } => is_plain_arg(self.ast, arg),
            _ => is_plain_arg(self.ast, a),
        };
        self.protos[proto].args.iter().all(|&a| match self.late_views.typed_args.get(&(proto, a)) {
            Some(ArgOutcome::Clean) => kept || plain(a),
            _ => true,
        })
    }

    /// Forgets the typed arguments of `proto`, so that a call through a view types them again, the
    /// definitions entered under them forgotten.
    pub fn drop_typed_args(&mut self, proto: usize) {
        self.late_views.kept.remove(&proto);
        self.protos[proto].typed = None;
        let args = self.protos[proto].args.clone();
        self.forget_definitions_since(&args, 0);
    }

    /// Records that the typed arguments of `proto` are those kept for the call through a view.
    pub fn keep_typed_args(&mut self, proto: usize) {
        self.late_views.kept.insert(proto);
    }

    /// Forgets how the arguments of `proto` fared.
    pub fn forget_typed_args(&mut self, proto: usize) {
        for a in &self.protos[proto].args {
            self.late_views.typed_args.remove(&(proto, *a));
        }
    }
}
