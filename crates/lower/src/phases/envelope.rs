// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Positioned.scala
//   compiler/src/dotty/tools/dotc/ast/Trees.scala
//! The spans of trees made by the phases, as dotty's `Positioned.envelope` gives them: the union of
//! their children's, and to children without one the end of those before, else the start of
//! those after.

use super::walk::children;
use crate::Lower;
use syntax::ast::Span;
use syntax::source::Offset;
use typer::tpd::{TNodeId, Tree};

/// dotty's `MaxOffset`, the end of a span marking children whose spans are still to assign.
const MAX_OFFSET: Offset = (1 << 26) - 1;

impl Lower<'_> {
    /// Gives `t` the span of its children if it has none; `t`.
    pub fn positioned(&mut self, t: TNodeId) -> TNodeId {
        if !self.tpd.span(t).exists() {
            let span = self.envelope(t, Span::NONE);
            self.tpd.get_mut(t).span = span;
        }
        t
    }

    /// Gives `t` the span of `start` and its children if it has none, as a parent with span
    /// `start` gives a new child; `t`.
    pub fn positioned_from(&mut self, t: TNodeId, start: Span) -> TNodeId {
        if !self.tpd.span(t).exists() {
            let span = self.envelope(t, start);
            self.tpd.get_mut(t).span = span;
        }
        t
    }

    /// Gives `t` span `span`, first assigning its children spans from `span`'s start if `t` has
    /// none (dotty's `withSpan`); `t`.
    pub fn with_span(&mut self, t: TNodeId, span: Span) -> TNodeId {
        if !self.tpd.span(t).exists() && span.exists() {
            self.envelope(t, span.start_pos());
        }
        self.tpd.get_mut(t).span = span;
        t
    }

    /// Copies `t` as dotty's tree copiers do after a child changed: its span recomputed from its
    /// children, assigning spans to those without, then set back with `with_span`.
    pub fn recopy(&mut self, t: TNodeId) {
        let span = self.tpd.span(t);
        self.tpd.get_mut(t).span = Span::NONE;
        self.positioned(t);
        self.with_span(t, span);
    }

    /// Recopies `t` if one of its children is a class literal without a span, as erasure leaves
    /// them.
    pub fn recopy_class_literals(&mut self, t: TNodeId) {
        let unpositioned = |&c: &TNodeId| {
            matches!(self.tpd.tree(c), Tree::ClassLiteral { .. }) && !self.tpd.span(c).exists()
        };
        if children(self.tpd, t).iter().any(unpositioned) {
            self.recopy(t);
        }
    }

    /// Assigns spans to those of `trees` without, as a dotty `Thicket` of them does.
    pub fn position_thicket(&mut self, trees: &[TNodeId]) {
        self.envelope_of(trees, Span::NONE);
    }

    /// The span a child `t` of `parent` without one gets when `parent` is copied: the end of the
    /// children before it, if any has a span.
    pub fn after_siblings(&self, parent: TNodeId, t: TNodeId) -> Option<Span> {
        let before = children(self.tpd, parent).into_iter().take_while(|&c| c != t);
        let span = before.fold(Span::NONE, |span, c| span.union(self.tpd.span(c)));
        span.exists().then(|| span.end_pos().to_synthetic())
    }

    /// The span a tree replacing `child` of `parent` gets as dotty's constructor of the parent's
    /// copy gives it: the end of the siblings before, else the start of the first sibling with a
    /// span, else the start of `parent`.
    pub fn copied_child_start(&self, parent: TNodeId, child: TNodeId) -> Span {
        self.after_siblings(parent, child).unwrap_or_else(|| {
            let siblings = children(self.tpd, parent).into_iter().filter(|&c| c != child);
            let start = siblings.map(|c| self.tpd.span(c)).filter(|s| s.exists()).map(|s| s.start()).min();
            start.map_or(self.tpd.span(parent).start_pos(), |s| Span::synthetic(s, s)).to_synthetic()
        })
    }

    /// `after_siblings` of `t` in the one of `trees` it is a child of.
    pub fn after_siblings_among(&self, trees: &[TNodeId], t: TNodeId) -> Option<Span> {
        let parent = trees.iter().find(|&&p| children(self.tpd, p).into_iter().any(|c| c == t))?;
        self.after_siblings(*parent, t)
    }

    /// The end of the constructor, parents and statements of class definition `td` in its own
    /// source, as a copy of its template gives a member added last.
    pub fn template_end(&self, td: TNodeId) -> Option<Offset> {
        let t = self.tpd.class_template(td)?;
        let stats = self.tpd.items(t.parents).iter().chain(self.tpd.items(t.body)).copied();
        let spans = [t.constr].into_iter().chain(stats).map(|s| self.tpd.span(s).without_inlined_call());
        spans.filter(|s| s.exists() && !s.is_in_other_source()).map(|s| s.end()).max()
    }

    /// The union of `start` and the spans of `t`'s children, assigning spans to those without.
    fn envelope(&mut self, t: TNodeId, start: Span) -> Span {
        let parts = children(self.tpd, t);
        self.envelope_of(&parts, start)
    }

    fn envelope_of(&mut self, parts: &[TNodeId], start: Span) -> Span {
        let mut marker = Span::synthetic(MAX_OFFSET, MAX_OFFSET);
        if start.is_in_other_source() || parts.iter().any(|&p| self.tpd.span(p).is_in_other_source()) {
            marker = marker.in_other_source();
        }

        let span = self.include_all(start, parts, marker);
        let span = if !span.exists() || span.end() != marker.end() {
            span
        } else if span.start() == marker.start() {
            Span::NONE
        } else {
            self.include_all(span.start_pos(), parts, marker)
        };
        span.to_synthetic()
    }

    fn include_all(&mut self, start: Span, parts: &[TNodeId], marker: Span) -> Span {
        parts.iter().fold(start, |span, &p| self.include(span, p, marker))
    }

    /// The union of `span` and the span of `p`, or, without either, `marker`; assigns `p` a span if
    /// it has none and `span` is not up to `marker`.
    fn include(&mut self, span: Span, p: TNodeId, marker: Span) -> Span {
        let own = self.tpd.span(p);
        if own.exists() {
            span.union(own)
        } else if span.exists() {
            if span.end() != marker.end() {
                let assigned = self.envelope(p, span.end_pos());
                self.tpd.get_mut(p).span = assigned;
            }
            span
        } else {
            marker
        }
    }
}
