//! Where dotty reports a type mismatch: the span of the tree as written.

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::Span;

impl Typer<'_> {
    /// Determines the span of `tree`, as written, pointing at its start, for the constructor call
    /// `new C` stands for, for the block of a closure and for a written method applied to implicit
    /// or no arguments, as `f[Int]` of `def f[A](using Ordering[A]): A`.
    pub fn written_span(&self, tree: TNodeId) -> Span {
        let span = self.tpd.span(tree);
        if let T::Block { expr, .. } = *self.tpd.tree(tree)
            && matches!(self.tpd.tree(expr), T::Closure { .. })
        {
            let closure = self.tpd.span(expr);
            return Span::new(closure.start(), closure.end(), closure.start());
        }
        let T::Apply { fun, args } = *self.tpd.tree(tree) else { return span };
        let instance = matches!(*self.tpd.tree(fun), T::Select { qualifier, .. }
            if self.tpd.items(args).is_empty() && matches!(self.tpd.tree(qualifier), T::New { .. }));
        match span.is_synthetic() && (instance || self.is_written_method(fun)) {
            true => Span::new(span.start(), span.end(), span.start()),
            false => span,
        }
    }

    /// Determines whether `fun` is a method written in the source, or one applied to the arguments
    /// of clauses the source leaves out.
    fn is_written_method(&self, fun: TNodeId) -> bool {
        let span = self.tpd.span(fun);
        match *self.tpd.tree(fun) {
            _ if span.exists() && !span.is_synthetic() => true,
            T::Apply { fun, .. } => self.is_written_method(fun),
            _ => false,
        }
    }
}
