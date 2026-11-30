// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Cyclic reference errors (dotty's `CyclicReferenceInvolving`, `IllegalCyclicTypeReference`)
//! and the completions of abstract types that decide whether one occurs.

use crate::tpd::{TNodeId, Tree as T};
use crate::typer::{Typer, errors};
use syntax::ast::{NodeId, Span, Tree};
use syntax::diag::{Message, MessageId};
use tasty::{Kind, SymbolId, Type, TypeId};

/// How many aliases `complete_lower_bound` follows.
const MAX_ALIASES: usize = 32;

/// Dotty's `CyclicReferenceInvolvingID`.
const CYCLIC_REFERENCE_INVOLVING: u16 = 46;

/// Dotty's `TypeMismatchID`.
const TYPE_MISMATCH: u16 = 7;

/// Dotty's `IllegalCyclicTypeReferenceID`.
const ILLEGAL_CYCLIC_TYPE_REFERENCE: u16 = 140;

/// The end of a cyclic reference error without `-explain-cyclic` (dotty's `CyclicMsg.context`).
const EXPLAIN_CYCLIC: &str = "\n\n Run with -explain-cyclic for more details.";

impl Typer<'_> {
    /// Reports at `span` that the info of `denot`, `class C` or `type T`, is needed while it is
    /// being computed (dotty's `CyclicReferenceInvolving`).
    pub fn report_cyclic_reference(&mut self, span: Span, denot: &str) {
        let text = format!("Cyclic reference involving {denot}{EXPLAIN_CYCLIC}");
        let id = MessageId { code: CYCLIC_REFERENCE_INVOLVING, kind: "Cyclic", explained: true };
        self.error_at(span, Message { text, id: Some(id) });
    }

    /// Reports at the point of type definition `tree` of `sym` that its bound or alias `part`, as
    /// `place` names it (`upper bound`), leads back to `sym` (dotty's `IllegalCyclicTypeReference`).
    pub fn report_illegal_cycle(&mut self, tree: NodeId, sym: SymbolId, place: &str, part: TypeId) {
        let (part, name) = (self.u.show_user(part), &self.u.symbol(sym).name);
        let text = format!(
            "illegal cyclic type reference: {place} {part} of type {name} refers back to the type itself\
             {EXPLAIN_CYCLIC}"
        );
        let id = MessageId { code: ILLEGAL_CYCLIC_TYPE_REFERENCE, kind: "Cyclic", explained: false };
        self.error_at(self.ast.span(tree).focus(), Message { text, id: Some(id) });
    }

    /// Completes the type definitions that the type arguments `args` of applied type tree `id`
    /// refer to, through aliases, as dotty's `preCheckKinds` does comparing their kinds with the
    /// parameters': `type A <: (B => Int); type B <: (A => Int)` completes `B` while typing `A`.
    /// Reports and returns whether one of them is being checked for cycles, as `A` in
    /// `class S[A <: B, B <: List[A]]`, where checking `A` types `B`.
    pub fn check_args_not_cyclic(&mut self, id: NodeId, args: &[TypeId]) -> bool {
        let checked = args.iter().find_map(|&a| {
            let widened = self.u.widen(a);
            self.complete_aliased(widened)
        });
        let Some(s) = checked else { return false };
        let denot = format!("type {}", self.u.symbol(s).name);
        self.report_cyclic_reference(self.ast.span(id).focus(), &denot);
        true
    }

    /// Completes the type definition that the lower bound of abstract type info `info` refers
    /// to, through aliases, as dotty's `boundsFromParams` does asking whether it is `Nothing`:
    /// `class S[A >: B, B <: List[A]]` completes `B` before `A`'s bounds are checked. One being
    /// checked for cycles is refused.
    pub fn complete_lower_bound(&mut self, info: TypeId) {
        let Some((lo, _)) = self.u.bounds(info) else { return };
        if let Some(checked) = self.complete_aliased(lo) {
            self.complete(checked);
        }
    }

    /// Completes the type definition that `t` refers to and those its aliases refer to, as
    /// dotty's `isRef` does; stops at and returns the first one being checked for cycles.
    fn complete_aliased(&mut self, mut t: TypeId) -> Option<SymbolId> {
        for _ in 0..MAX_ALIASES {
            let s = self.u.sym_of(t)?;
            if !self.u.is_type_symbol(s) || self.u.symbol(s).kind == Kind::Class {
                return None;
            }
            if self.syms.checking.contains(&s) {
                return Some(s);
            }
            self.complete(s);
            let info = self.u.info(s);
            let Type::Alias(alias) = *self.u.ty(info) else { return None };
            t = alias;
        }
        None
    }

    /// Reports type tree `id`, typed as `typed`, if it refers to a type definition whose type
    /// parameters are being completed, as `U` in `type U[A <: U[Int]] = Int`, and gives `typed`
    /// an error type (dotty's `CyclicReference` on the info of a type definition its
    /// `completerTypeParams` need). A projection `K#U` is a type mismatch of its prefix with
    /// `?{ U: ? }`, as dotty's selection on the prefix reports it. A tree typed again reports once.
    pub fn check_params_not_completing(&mut self, id: NodeId, typed: TNodeId) {
        let Some(s) = self.tpd.sym(typed) else { return };
        if !self.syms.params_completing.contains(&s) {
            return;
        }
        self.tpd.get_mut(typed).tpe = Some(self.u.intern_type(Type::Error));
        if self.reported_cycle_at(id) {
            return;
        }
        if let T::Select { qualifier, name } = *self.tpd.tree(typed)
            && self.is_projection(id)
        {
            let found = self.u.show_user(self.tpd.tpe(qualifier));
            let required = format!("?{{ {}: ? }}", self.text(name.name));
            self.error_at(self.tpd.span(qualifier), errors::type_mismatch(&found, &required));
            return;
        }
        let denot = format!("type {}", self.u.symbol(s).name);
        self.report_cyclic_reference(self.ast.span(id).focus(), &denot);
    }

    /// Reports applied type tree `id`, its arguments not typed, if its type constructor, typed as
    /// `tpt`, is an abstract type or type parameter whose info is being checked for cycles, as
    /// `X[Int]` in `trait T[X <: Z, Z >: X[Int]]` (dotty's `CyclicReference` from the type
    /// parameters of a type whose info is `NoCompleter` during `checkNonCyclic`); returns whether
    /// it is. A tree typed again reports once.
    pub fn check_tycon_not_checked(&mut self, id: NodeId, tpt: TNodeId) -> bool {
        let Some(s) = self.tpd.sym(tpt) else { return false };
        if self.u.symbol(s).kind == Kind::Class || !self.syms.checking.contains(&s) {
            return false;
        }
        if !self.reported_cycle_at(id) {
            let denot = format!("type {}", self.u.symbol(s).name);
            self.report_cyclic_reference(self.ast.span(id).focus(), &denot);
        }
        true
    }

    /// Whether a cyclic reference or a type mismatch standing for one was reported at the start
    /// of tree `id`.
    fn reported_cycle_at(&self, id: NodeId) -> bool {
        let start = self.ast.span(id).start();
        let codes = [TYPE_MISMATCH, CYCLIC_REFERENCE_INVOLVING];
        self.diags.items.iter().any(|d| d.start == start && d.id.is_some_and(|i| codes.contains(&i.code)))
    }

    /// Whether type tree `id` is a projection `P#U`: a selection on a type, not on a path.
    fn is_projection(&self, id: NodeId) -> bool {
        let Tree::Select { qualifier, .. } = *self.ast.tree(id) else { return false };
        match *self.ast.tree(qualifier) {
            Tree::Ident { name } | Tree::Select { name, .. } => name.is_type,
            Tree::This { .. } | Tree::Super { .. } => false,
            _ => true,
        }
    }
}
