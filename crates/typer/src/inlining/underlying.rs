// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//! `Term.underlying` and `Term.underlyingArgument` of `quotes.reflect`.

use super::Reflect;
use crate::tpd::{Mark, Slot, TNodeId, Tree as T};
use tasty::tags::{INLINEPROXY, SYNTHETIC};
use tasty::{Kind, SymbolId};

/// Finds the definition a symbol keeps (dotty's `Symbol.defTree`), if any.
pub type Definition<'d> = dyn FnMut(&mut Reflect<'_>, SymbolId) -> Option<TNodeId> + 'd;

/// Maps trees to their underlying trees.
struct Underlying<'d> {
    /// Whether only references to inline proxies and synthetic values are replaced.
    proxies: bool,
    definition: &'d mut Definition<'d>,
}

impl Reflect<'_> {
    /// `Term.underlying` (dotty's `MapToUnderlying`): `t` and its subtrees without the inlined
    /// trees without bindings, empty blocks and argument names, references to local values and
    /// parameterless methods whose `definition` is kept replaced by their right-hand sides, the
    /// trees changed copied. Such a right-hand side has the inline calls the typer left in it.
    pub fn underlying<'d>(&mut self, t: TNodeId, definition: &'d mut Definition<'d>) -> TNodeId {
        Underlying { proxies: false, definition }.mapped(self, t, false)
    }

    /// `Term.underlyingArgument`: `underlying` replacing only references to inline proxies and
    /// synthetic values.
    pub fn underlying_argument<'d>(&mut self, t: TNodeId, definition: &'d mut Definition<'d>) -> TNodeId {
        Underlying { proxies: true, definition }.mapped(self, t, false)
    }
}

impl Underlying<'_> {
    /// `t` mapped to its underlying tree; `in_rhs` in the right-hand side of a definition.
    fn mapped(&mut self, r: &mut Reflect<'_>, t: TNodeId, in_rhs: bool) -> TNodeId {
        let inner = match *r.tpd.tree(t) {
            T::Inlined { call: Some(call), .. } if in_rhs && r.tpd.has_mark(t, Mark::InlinedAfterTyper) => {
                Some(call)
            }
            T::Inlined { bindings, expansion, .. } if bindings.is_empty() => Some(expansion),
            T::Block { stats, expr } if stats.is_empty() => Some(expr),
            T::NamedArg { arg, .. } => Some(arg),
            T::Ident { .. } => {
                if let Some(rhs) = r.tpd.sym(t).and_then(|s| self.local_rhs(r, s)) {
                    return self.mapped(r, rhs, true);
                }
                None
            }
            _ => None,
        };
        if let Some(inner) = inner {
            return self.mapped(r, inner, in_rhs);
        }

        let mut tree = r.tpd.tree(t).clone();
        let mut slots = tree.slots();
        let mut changed = false;
        for slot in slots.iter_mut() {
            match slot {
                Slot::Node(c) | Slot::Opt(Some(c)) => changed |= self.replace(r, c, in_rhs),
                Slot::List(l) => {
                    let mut items = r.tpd.items(*l).to_vec();
                    if items.iter_mut().fold(false, |any, c| self.replace(r, c, in_rhs) | any) {
                        *l = r.tpd.list(&items);
                        changed = true;
                    }
                }
                Slot::Opt(None) | Slot::Clauses(_) => {}
            }
        }
        if !changed {
            return t;
        }
        tree.set_slots(&slots);
        let node = r.tpd.get(t);
        let (span, tpe, sym) = (node.span, node.tpe, node.sym);
        r.tpd.node(tree, span, tpe, sym)
    }

    /// Replaces `c` by its underlying tree; whether that is another tree.
    fn replace(&mut self, r: &mut Reflect<'_>, c: &mut TNodeId, in_rhs: bool) -> bool {
        let new = self.mapped(r, *c, in_rhs);
        std::mem::replace(c, new) != new
    }

    /// The right-hand side of the definition `s` keeps, if a reference to `s` is replaced: `s` is
    /// a value or parameterless method owned by a term, but for an object.
    fn local_rhs(&mut self, r: &mut Reflect<'_>, s: SymbolId) -> Option<TNodeId> {
        let sym = r.u.symbol(s);
        let local = sym.owner.is_some_and(|o| r.u.symbol(o).kind.is_term());
        let skipped = !self.proxies || sym.flags.has(INLINEPROXY) || sym.flags.has(SYNTHETIC);
        if !skipped || !matches!(sym.kind, Kind::Val | Kind::Def) || !local || r.u.is_module(s) {
            return None;
        }
        let definition = (self.definition)(r, s)?;
        match *r.tpd.tree(definition) {
            T::ValDef { rhs, .. } => rhs,
            T::DefDef { paramss, rhs, .. } if paramss.is_empty() => rhs,
            _ => None,
        }
    }
}
