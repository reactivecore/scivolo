// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Assignments to what is no variable and has no setter (dotty's `reassignmentToVal`).

use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, Tree};

impl Typer<'_> {
    /// Reports assignment `id` of `rhs` to `lhs` of tree `lhs_tree`, no variable and without a
    /// setter, as `ReassignmentToVal` unless typing `lhs` failed, and the errors of `rhs`; its
    /// error tree. Refuses one to a member of a JDK class that javalib declares, as
    /// `FilterInputStream.in`, which the JDK may have as a field.
    pub fn reassignment_to_val(
        &mut self,
        id: NodeId,
        (lhs, lhs_tree): (TNodeId, NodeId),
        rhs: NodeId,
        (pt, ctx): (Pt, Ctx),
    ) -> TNodeId {
        if self.tpd.sym(self.tpd.meth_part(lhs)).is_some_and(|s| self.stands_for_jdk_member(s)) {
            return self.unsupported(id, "assignment to a non-variable of javalib");
        }
        if !self.is_error(lhs) {
            let name = match *self.ast.tree(lhs_tree) {
                Tree::Ident { name } | Tree::Select { name, .. } => self.text(name.name).to_owned(),
                _ => {
                    let sym = self.tpd.sym(self.tpd.meth_part(lhs));
                    sym.map_or_else(String::new, |s| self.u.symbol(s).name.clone())
                }
            };
            let boolean = self.boolean();
            let boolean = matches!(pt, Pt::Type(p) if self.u.dealias(p) == boolean);
            self.error(id, super::errors::reassignment_to_val(&name, boolean));
        }

        self.typed(rhs, Pt::Any, ctx);
        self.error_tree(self.ast.span(id))
    }
}
