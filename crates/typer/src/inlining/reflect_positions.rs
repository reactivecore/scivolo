// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Positioned.scala
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The spans of the trees `quotes.reflect` builds.

use super::Reflect;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::Span;

impl Reflect<'_> {
    /// Gives `t` the span of the macro expansion, its subtrees without a span placed as by
    /// `positioned`, else at the expansion's start (dotty's `withDefaultPos`).
    pub fn with_default_pos(&mut self, t: TNodeId) -> TNodeId {
        if !self.envelope(t, Span::NONE).exists() {
            let start = self.span.start_pos();
            self.envelope(t, start);
        }
        self.tpd.get_mut(t).span = self.span;
        t
    }

    /// Gives `t` the synthetic span enclosing its subtrees, a subtree without a span placed at
    /// the end of those before it, else at the start of those after it (the span dotty's
    /// `Positioned` gives a tree it makes).
    pub fn positioned(&mut self, t: TNodeId) -> TNodeId {
        let span = self.envelope(t, Span::NONE);
        self.tpd.get_mut(t).span = span;
        t
    }

    /// The span enclosing `t`'s subtrees of the expansion's source from `start` on, placing the
    /// subtrees without a span (dotty's `Positioned.envelope`).
    fn envelope(&mut self, t: TNodeId, start: Span) -> Span {
        if let T::Inlined { call, .. } = self.tpd.tree(t) {
            return call.map_or(Span::NONE, |c| self.tpd.span(c));
        }
        let children = self.tpd.children(t);
        let (mut span, mut left) = (start, false);
        for pass in 0..2 {
            for c in children.clone() {
                let s = self.tpd.span(c);
                if s.is_in_other_source() || s.is_inlined_call() {
                    continue;
                }
                if s.exists() {
                    span = span.union(s);
                } else if span.exists() {
                    let placed = self.envelope(c, span.end_pos());
                    self.tpd.get_mut(c).span = placed;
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
