// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//   compiler/src/dotty/tools/dotc/ast/Positioned.scala

use super::Unpickler;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::Span;
use tasty::NodeId;

impl Unpickler<'_> {
    /// Gives `t`, read from `id`, the span pickled for `id`, else the one it has, else the
    /// envelope of its children's (dotty's `setSpan` over `Positioned.envelope`); a span in
    /// another source unless a whole file is read.
    pub fn positioned(&mut self, id: NodeId, t: TNodeId) -> TNodeId {
        let addr = self.ast().node(id).addr;
        let whole_file = self.stubs.is_some();
        let pickled = self.u.body_info(self.file).ok().and_then(|i| i.span(addr)).map(|s| {
            let span = match s.point {
                Some(p) => Span::new(s.start, s.end, p),
                None => Span::synthetic(s.start, s.end),
            };
            if whole_file { span } else { span.in_other_source() }
        });
        let envelope = self.envelope(t, Span::NONE);
        let span = match pickled {
            Some(s) => s,
            None if self.tpd.span(t).exists() => return t,
            None => envelope,
        };
        self.tpd.get_mut(t).span = span;
        t
    }

    /// The span enclosing `t`'s children from `start` on, a child without a span given the end
    /// of the spans before it (dotty's `Positioned.envelope`).
    fn envelope(&mut self, t: TNodeId, start: Span) -> Span {
        if let T::Inlined { call, .. } = self.tpd.tree(t) {
            return call.map_or(Span::NONE, |c| self.tpd.span(c));
        }
        let children = self.tpd.children(t);
        let mut span = start;
        let mut left = false;
        for pass in 0..2 {
            for c in children.clone() {
                let s = self.tpd.span(c);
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
