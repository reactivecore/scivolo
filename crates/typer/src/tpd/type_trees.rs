//! What the pickler reads of type trees beside their types.

use super::{TNodeId, Tpd};
use syntax::ast::Span;

impl Tpd {
    /// Positions the annotation of type tree `tpt`'s annotated type, made without an annotation
    /// tree, at `span` (dotty's `Annotation(cls, span)`).
    pub fn set_annotation_span(&mut self, tpt: TNodeId, span: Span) {
        self.annotation_spans.insert(tpt, span);
    }

    /// The span of the annotation of type tree `tpt`'s annotated type, if set.
    pub fn annotation_span(&self, tpt: TNodeId) -> Option<Span> {
        self.annotation_spans.get(&tpt).copied()
    }
}
