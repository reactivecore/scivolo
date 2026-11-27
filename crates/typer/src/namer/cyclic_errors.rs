// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! Cyclic reference errors (dotty's `CyclicReferenceInvolving`, `IllegalCyclicTypeReference`).

use crate::typer::Typer;
use syntax::ast::{NodeId, Span};
use syntax::diag::{Message, MessageId};
use tasty::{Kind, SymbolId, TypeId};

/// Dotty's `CyclicReferenceInvolvingID`.
const CYCLIC_REFERENCE_INVOLVING: u16 = 46;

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

    /// Reports at type definition `tree` of `sym` that its bound or alias `part`, as `place`
    /// names it (`upper bound`), leads back to `sym` (dotty's `IllegalCyclicTypeReference`).
    pub fn report_illegal_cycle(&mut self, tree: NodeId, sym: SymbolId, place: &str, part: TypeId) {
        let (part, name) = (self.u.show_user(part), &self.u.symbol(sym).name);
        let text = format!(
            "illegal cyclic type reference: {place} {part} of type {name} refers back to the type itself\
             {EXPLAIN_CYCLIC}"
        );
        let id = MessageId { code: ILLEGAL_CYCLIC_TYPE_REFERENCE, kind: "Cyclic", explained: false };
        self.error(tree, Message { text, id: Some(id) });
    }

    /// Checks that no type argument of applied type tree `id` is a type definition whose info is
    /// being checked for cycles, as forcing its info to compare the argument's kind with its
    /// parameter's would be: `class S[A <: B, B <: List[A]]`, where checking `A` types `B`
    /// (the cycle part of dotty's `preCheckKinds`). Returns whether one is.
    pub fn check_args_not_cyclic(&mut self, id: NodeId, args: &[TypeId]) -> bool {
        let checked = args.iter().find_map(|&a| {
            let widened = self.u.widen(a);
            let s = self.u.sym_of(widened)?;
            let abstract_type = self.u.is_type_symbol(s) && self.u.symbol(s).kind != Kind::Class;
            (abstract_type && self.syms.checking.contains(&s)).then_some(s)
        });
        let Some(s) = checked else { return false };
        let denot = format!("type {}", self.u.symbol(s).name);
        let span = self.ast.span(id);
        self.report_cyclic_reference(span, &denot);
        true
    }
}
