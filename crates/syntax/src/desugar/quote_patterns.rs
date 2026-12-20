// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/QuotesAndSplices.scala
//! The type variables a quote pattern starts with, `type t` in `'{ type t; $x: List[t] }`.

use super::Desugar;
use crate::ast::{Attrs, NodeId, Tree};
use crate::names::is_var_pattern_name;

impl Desugar<'_> {
    /// Removes the type variables with context bounds, as `type t : List`, that quote pattern body
    /// `body` defines at its start, each reported (the check of dotty's `typedQuotePattern`).
    pub fn without_bounded_type_variables(&mut self, body: NodeId) -> NodeId {
        let Tree::Block { stats, expr } = *self.ast.tree(body) else { return body };
        let stats = self.ast.items(stats).to_vec();
        let count = stats.iter().take_while(|&&s| self.is_type_variable(s)).count();
        let (variables, rest) = stats.split_at(count);
        let (bounded, kept): (Vec<_>, Vec<_>) =
            variables.iter().copied().partition(|&v| self.has_context_bounds(v));
        if bounded.is_empty() {
            return body;
        }

        for v in bounded {
            self.error(v, "Quote type variable definition cannot have context bounds");
        }
        let stats = self.list(&[&kept[..], rest].concat());
        self.ast.derived(body, Tree::Block { stats, expr })
    }

    /// Determines whether statement `s` is `type t` of a variable's name, not back-quoted.
    fn is_type_variable(&self, s: NodeId) -> bool {
        matches!(*self.ast.tree(s), Tree::TypeDef { name, .. }
            if !self.ast.attrs(s).contains(Attrs::BACKQUOTED) && is_var_pattern_name(self.text(name)))
    }

    /// Determines whether type definition `def` has context bounds.
    fn has_context_bounds(&self, def: NodeId) -> bool {
        let Tree::TypeDef { rhs, .. } = *self.ast.tree(def) else { return false };
        let bounds = match *self.ast.tree(rhs) {
            Tree::LambdaTypeTree { body, .. } => body,
            _ => rhs,
        };
        matches!(self.ast.tree(bounds), Tree::ContextBounds { .. })
    }
}
