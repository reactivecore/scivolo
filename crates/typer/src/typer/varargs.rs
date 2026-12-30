// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala

use super::harmonize::Before;
use super::{Pt, Refusal, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{NodeId, Tree};
use tasty::{SymbolId, TypeId};

/// The repeated parameter of a call, whose arguments become one sequence literal.
#[derive(Clone, Copy)]
pub struct Varargs {
    /// The type of the parameter's elements.
    pub elem: TypeId,
    /// The called method.
    pub meth: Option<SymbolId>,
    /// The call's result type, whose type variables the elements may instantiate.
    pub result: TypeId,
    /// Whether the elements are by-name, `=> T*`.
    pub by_name: bool,
    /// The sequence argument `xs = ys*` of a call with named or default arguments, passed instead
    /// of elements.
    pub seq: Option<NodeId>,
    /// The value of `seq` as overload resolution typed it.
    pub seq_pre: Option<TNodeId>,
}

impl Typer<'_> {
    /// Packs the typed arguments `elems` of repeated parameter `v`, given after tree `before`,
    /// into a sequence literal (dotty's `makeVarArg`), harmonized if the call's result type is
    /// open, with the constraint reset to `typed`, taken before the first element was typed;
    /// gives `v`'s sequence argument typed instead if it has one.
    pub fn packed_varargs(
        &mut self,
        elems: Vec<TNodeId>,
        (before, typed): (TNodeId, Option<Before>),
        v: &Varargs,
        ctx: Ctx,
    ) -> Result<TNodeId, Refusal> {
        if let Some(seq) = v.seq {
            let elem = self.java_formal(v.meth, usize::MAX, v.elem);
            return Ok(self.named_sequence_arg(seq, v.seq_pre, elem, ctx));
        }

        let elems = match self.is_open(v.result) {
            true => self.harmonic(elems, Pt::Type(v.elem), typed, ctx)?,
            false => elems,
        };

        let at = self.tpd.span(before).end_pos();
        let elem = self.normalized_tuple_type(v.elem);
        let elem = self.java_object_elem(v.meth, elem);
        let arg = self.seq_literal(&elems, elem, at);
        if let T::Typed { expr, .. } = *self.tpd.tree(arg) {
            if v.by_name {
                self.type_seq_literal(expr);
            }
            self.note_spreads(expr, ctx);
        }
        Ok(arg)
    }

    /// Whether argument `a` is a sequence passed to a repeated parameter, `xs*` or `p = xs*`.
    pub fn is_sequence_arg(&self, a: NodeId) -> bool {
        match *self.ast.tree(a) {
            Tree::NamedArg { arg, .. } => self.is_sequence_arg(arg),
            Tree::Typed { tpt, .. } => {
                matches!(*self.ast.tree(tpt), Tree::Ident { name } if self.text(name.name) == "_*")
            }
            _ => false,
        }
    }

    /// Types sequence argument `a`, named or not, passed to a repeated parameter of element type
    /// `elem`, as `pretyped_sequence_arg` does with `pre`, its value typed by overload resolution.
    pub fn named_sequence_arg(&mut self, a: NodeId, pre: Option<TNodeId>, elem: TypeId, ctx: Ctx) -> TNodeId {
        let Tree::NamedArg { name, arg } = *self.ast.tree(a) else {
            return self.pretyped_sequence_arg(a, pre, elem, ctx);
        };
        let arg = self.pretyped_sequence_arg(arg, pre, elem, ctx);
        let tpe = self.tpd.get(arg).tpe;
        self.tpd.node(T::NamedArg { name, arg }, self.ast.span(a), tpe, None)
    }
}
