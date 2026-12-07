// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PatternMatcher.scala
//! The state of the pattern being typed.

use super::Typer;
use syntax::ast::{NodeId, Span, Tree};

impl Typer<'_> {
    /// Records the start of bind `id` for the typed pattern its body `body` is or binds through
    /// further binds and parentheses, unless an enclosing bind recorded it (dotty's `swapBind`).
    pub fn record_typed_pattern_start(&mut self, id: NodeId, mut body: NodeId) {
        while let Tree::Bind { body: inner, .. } | Tree::Parens { t: inner } = *self.ast.tree(body) {
            body = inner;
        }
        let recorded = self.typed_pattern_start.is_some_and(|(p, _)| p == body);
        if matches!(self.ast.tree(body), Tree::Typed { .. }) && !recorded {
            self.typed_pattern_start = Some((body, self.ast.span(id).start()));
        }
    }

    /// Moves the bind start recorded for typed pattern `from` to `to`, its rewrite.
    pub fn move_typed_pattern_start(&mut self, from: NodeId, to: NodeId) {
        if let Some((p, start)) = self.typed_pattern_start
            && p == from
        {
            self.typed_pattern_start = Some((to, start));
        }
    }

    /// Determines where the type test of typed pattern `id` is reported: from the start of the
    /// bind recorded for it, else of its own, to its end, pointing at the start.
    pub fn typed_pattern_span(&self, id: NodeId) -> Span {
        let span = self.ast.span(id);
        let start = match self.typed_pattern_start {
            Some((p, start)) if p == id => start,
            _ => span.start(),
        };
        Span::new(start, span.end(), start)
    }
}
