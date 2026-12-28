// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PatternMatcher.scala
//   compiler/src/dotty/tools/dotc/quoted/QuotePatterns.scala
//! The state of the pattern being typed.

use super::Typer;
use rustc_hash::FxHashSet;
use syntax::ast::{NodeId, Span, Tree};
use syntax::source::Offset;
use tasty::{SymbolId, TypeId};

/// The state of the patterns being typed.
#[derive(Default)]
pub struct PatternState {
    /// The selector type of the match on an `@unchecked` selector whose cases are being typed,
    /// none outside such a match.
    pub unchecked_selector: Option<TypeId>,
    /// The value the pattern being typed is tested on, if it is not of the type the pattern is
    /// typed against. Taken by the typed or extractor pattern it is for.
    pub component: Option<TestedValue>,
    /// The typed pattern a bind `x @ (p: T)` or `x: T` binds, where its type test is reported.
    typed_start: Option<TypedPatternStart>,
    /// The types typed patterns bind whose bounds the selector gave.
    pub known_types: FxHashSet<SymbolId>,
}

/// The value a pattern is tested on.
#[derive(Clone, Copy)]
pub enum TestedValue {
    /// A value of this type, as an extractor gives it for an argument pattern (`component_types`).
    Of(TypeId),
    /// A value of the pattern's own type, as a quote pattern gives it for the pattern of a splice
    /// (dotty's `QuotePatterns.encode`).
    Own,
}

impl TestedValue {
    /// Gives the type of the value for a pattern of type `own`.
    pub fn type_for(self, own: TypeId) -> TypeId {
        match self {
            TestedValue::Of(value) => value,
            TestedValue::Own => own,
        }
    }
}

/// A typed pattern and the start of the bind that binds it.
#[derive(Clone, Copy)]
struct TypedPatternStart {
    pattern: NodeId,
    start: Offset,
}

impl Typer<'_> {
    /// Records the value `component` that pattern `a`, typed next, is tested on, if it is a typed
    /// or extractor pattern or alternatives, which take it before anything else is typed.
    pub fn set_component(&mut self, mut a: NodeId, component: Option<TestedValue>) {
        while let Tree::Bind { body: inner, .. }
        | Tree::Parens { t: inner }
        | Tree::NamedArg { arg: inner, .. } = *self.ast.tree(a)
        {
            a = inner;
        }
        let takes =
            matches!(self.ast.tree(a), Tree::Apply { .. } | Tree::Typed { .. } | Tree::Alternative { .. });
        self.pattern.component = component.filter(|_| takes);
    }

    /// Records the start of bind `id` for the typed or extractor pattern its body `body` is or
    /// binds through further binds and parentheses, unless an enclosing bind recorded it (dotty's
    /// `swapBind`).
    pub fn record_typed_pattern_start(&mut self, id: NodeId, mut body: NodeId) {
        while let Tree::Bind { body: inner, .. } | Tree::Parens { t: inner } = *self.ast.tree(body) {
            body = inner;
        }
        let recorded = self.pattern.typed_start.is_some_and(|s| s.pattern == body);
        if matches!(self.ast.tree(body), Tree::Typed { .. } | Tree::Apply { .. }) && !recorded {
            let start = self.ast.span(id).start();
            self.pattern.typed_start = Some(TypedPatternStart { pattern: body, start });
        }
    }

    /// Moves the bind start recorded for typed pattern `from` to `to`, its rewrite.
    pub fn move_typed_pattern_start(&mut self, from: NodeId, to: NodeId) {
        if let Some(s) = &mut self.pattern.typed_start
            && s.pattern == from
        {
            s.pattern = to;
        }
    }

    /// Determines where the type test of typed or extractor pattern `id` is reported: from the
    /// start of the bind recorded for it, else of its own, to its end, pointing at the start.
    pub fn typed_pattern_span(&self, id: NodeId) -> Span {
        let span = self.ast.span(id);
        let start = match self.pattern.typed_start {
            Some(s) if s.pattern == id => s.start,
            _ => span.start(),
        };
        Span::new(start, span.end(), start)
    }
}
