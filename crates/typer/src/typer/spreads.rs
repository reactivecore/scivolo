// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Spreads `xs*` among the other arguments of a repeated parameter (`experimental.multiSpreads`):
//! `<special-ops>.spread[T](xs)` in the sequence literal while typing; `spread_flattening` makes
//! the `VarArgsBuilder` call chain once the unit is typed.

use super::Typer;
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::{name_kinds, nme};
use syntax::ast::{NodeId, Span};
use tasty::{ANY, Type, TypeId};

impl Typer<'_> {
    /// Sequence argument `a` among others passed to a repeated parameter of element type `elem`:
    /// `spread[elem](xs)`, of `pre` if overload resolution typed it.
    pub fn spread_arg(&mut self, a: NodeId, pre: Option<TNodeId>, elem: TypeId, ctx: Ctx) -> TNodeId {
        let typed = self.pretyped_sequence_arg(a, pre, elem, ctx);
        let T::Typed { expr, .. } = *self.tpd.tree(typed) else { return typed };
        let spread = crate::special::spread_method(self.u);
        let span = self.tpd.span(expr);
        let at = span.start_pos();
        let fun_tpe = self.u.intern_type(Type::Sym(None, spread));
        let fun = self.build().ident(spread, fun_tpe, at);
        let targ = self.type_tree(elem, at, true);
        let binder = self.u.fresh_binder();
        let params = [(self.u.intern_name(&name_kinds::synthetic_param(0)), ANY)];
        let info = self.u.intern_method(binder, &params, elem, false, false);
        let fun = self.build().type_apply(fun, &[targ], info, at);
        self.build().apply(fun, &[expr], elem, span.to_synthetic())
    }

    /// The spread `spread(xs)` makes of `xs`, if `t` is one.
    pub fn spread_of(&self, t: TNodeId) -> Option<TNodeId> {
        let T::Apply { fun, args } = *self.tpd.tree(t) else { return None };
        let s = self.tpd.sym(self.tpd.meth_part(fun))?;
        let ops = self.u.symbol(s).owner.is_some_and(|o| self.u.symbol(o).name == nme::OPS_PACKAGE);
        let &[xs] = self.tpd.items(args) else { return None };
        (ops && self.u.symbol(s).name == nme::SPREAD).then_some(xs)
    }

    /// Records sequence literal `seq`, typed in `ctx`, if it has spreads; its element type tree
    /// is at the first one's start, as the one tree dotty shares with them.
    pub fn note_spreads(&mut self, seq: TNodeId, ctx: Ctx) {
        let T::SeqLiteral { elems, elemtpt } = *self.tpd.tree(seq) else { return };
        let spreads: Vec<TNodeId> =
            self.tpd.items(elems).iter().copied().filter(|&e| self.spread_of(e).is_some()).collect();
        let Some(&first) = spreads.first() else { return };
        let at = self.tpd.span(first).start_pos();
        self.tpd.get_mut(elemtpt).span = at;
        for &s in &spreads[1..] {
            let T::Apply { fun, .. } = *self.tpd.tree(s) else { continue };
            let end = self.tpd.span(s).end();
            self.tpd.get_mut(s).span = Span::synthetic(at.start(), end);
            let mut parts = vec![fun];
            while let Some(p) = parts.pop() {
                self.tpd.get_mut(p).span = at;
                parts.extend(self.tpd.children(p));
            }
        }
        self.spread_ctxs.insert(seq, ctx);
    }
}
