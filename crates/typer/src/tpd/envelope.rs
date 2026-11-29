// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Positioned.scala
//! New trees, and the spans of trees made without one, given by the trees around them (dotty's
//! `Positioned.envelope`).

use super::{Node, TNodeId, Tpd, Tree as T};
use syntax::ast::Span;
use tasty::{SymbolId, TypeId};

impl Tpd {
    /// Adds tree `tree` at `span` of type `tpe` and symbol `sym`, placing its children that wait
    /// for a span.
    pub fn node(&mut self, tree: T, span: Span, tpe: Option<TypeId>, sym: Option<SymbolId>) -> TNodeId {
        self.nodes.push(Node { tree, span, tpe, sym });
        let id = TNodeId::new(self.nodes.len() - 1);
        if self.spanless > 0 {
            self.place_spanless_children(id, span);
        }
        id
    }

    /// Adds a type tree of type `tpe` without a span; the tree built over it gives it one, as
    /// dotty's `TypeTree(tpe)` gets one from its parent.
    pub fn spanless_type_tree(&mut self, tpe: TypeId) -> TNodeId {
        self.spanless += 1;
        self.node(T::TypeTree { inferred: false }, Span::NONE, Some(tpe), None)
    }

    /// Gives the children of new tree `t` at `span` that have no span one, while trees made by
    /// `spanless_type_tree` wait for theirs (dotty's `Positioned` constructor and `withSpan`).
    pub fn place_spanless_children(&mut self, t: TNodeId, span: Span) {
        let children = self.children(t);
        let waiting = |tpd: &Self| children.clone().into_iter().filter(|&c| !tpd.span(c).exists()).count();
        let before = waiting(self);
        if before == 0 {
            return;
        }
        self.envelope(t, Span::NONE);
        if span.exists() {
            self.envelope(t, span.start_pos());
        }
        let placed = before - waiting(self);
        self.spanless = self.spanless.saturating_sub(placed);
    }

    /// Determines the span enclosing `t`'s children from `start` on, a child without a span
    /// given the end of the spans before it, or else the start of those after it (dotty's
    /// `Positioned.envelope`).
    pub fn envelope(&mut self, t: TNodeId, start: Span) -> Span {
        if let T::Inlined { call, .. } = self.tree(t) {
            return call.map_or(Span::NONE, |c| self.span(c));
        }
        let children = self.children(t);
        let mut span = start;
        let mut left = false;
        for pass in 0..2 {
            for c in children.clone() {
                let s = self.span(c);
                if s.exists() {
                    span = span.union(s);
                } else if span.exists() {
                    let placed = self.envelope(c, span.end_pos());
                    self.get_mut(c).span = placed;
                } else {
                    left = true;
                }
            }
            if pass > 0 || !left || !span.exists() {
                break;
            }
            span = span.start_pos();
        }
        span.to_synthetic()
    }
}
