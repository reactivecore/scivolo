// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Dynamic.scala
//! The arguments of structural calls as arguments of `applyDynamic`.

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{NodeId, TName, Tree};

impl Typer<'_> {
    /// Gives typed argument `arg` of a structural method as an argument of `applyDynamic`: that of
    /// a repeated parameter as the sequence argument `xs*`, as dotty passes it on.
    pub fn structural_arg(&mut self, arg: TNodeId) -> NodeId {
        let T::Typed { expr, .. } = *self.tpd.tree(arg) else { return self.spliced(arg) };
        if self.repeated_elem(self.tpd.tpe(arg)).is_none() {
            return self.spliced(arg);
        }
        self.type_seq_literal(expr);
        let span = self.tpd.span(arg);
        let expr = self.spliced(expr);
        let name = TName { name: self.name("_*"), is_type: true };
        let tpt = self.ast.node(Tree::Ident { name });
        self.ast.with_span(tpt, span.end_pos());
        let sequence = self.ast.node(Tree::Typed { expr, tpt });
        self.ast.with_span(sequence, span);
        sequence
    }
}
