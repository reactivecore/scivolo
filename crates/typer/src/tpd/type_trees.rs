//! What the pickler reads of type trees beside their types.

use super::{TNodeId, Tpd};
use syntax::ast::Span;
use tasty::{Type, TypeId, Universe};

impl Tpd {
    /// Returns `parent` annotated with typed annotation `annot`, told from the same type with
    /// another annotation tree unless `annot` is a capture set (dotty's `AnnotatedType` holds the
    /// tree). An annotation of the source typed again, as in a pattern typed against its selector,
    /// gives the same type, which holds the first tree.
    pub fn annotated_by(&mut self, u: &mut Universe, parent: TypeId, annot: TNodeId) -> TypeId {
        let class = self.tpe(annot);
        if u.is_capture_set(class) {
            return u.intern_type(Type::Annotated(parent, class));
        }
        let span = self.span(annot);
        let tree = match span.exists() && !span.is_in_other_source() {
            true => *(self.source_annotations.entry((span.start(), span.end(), class)))
                .or_insert_with(|| u.fresh_annotation_tree()),
            false => u.fresh_annotation_tree(),
        };
        self.held_annotations.entry(tree).or_insert(Ok(annot));
        u.annotated_with_tree(parent, class, tree)
    }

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
