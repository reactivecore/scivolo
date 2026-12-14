// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Setters that only a refinement declares, as `x_=` of `q: { def x: Int; def x_=(i: Int): Unit }`
//! or of a self type (the setter case of dotty's `typedAssign`).

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{NodeId, TName, Tree};

impl Typer<'_> {
    /// Selects `q.x_=` for assignment target `lhs`, `q.x` of tree `lhs_tree`, if a refinement of
    /// the type of `q` declares it; `q` is `structural`, the qualifier of a structural value, the
    /// one `lhs` selects `x` from, or the `this` of the class an identifier `x` belongs to.
    pub fn refined_setter(
        &mut self,
        lhs: TNodeId,
        lhs_tree: NodeId,
        structural: Option<TNodeId>,
    ) -> Option<NodeId> {
        if self.is_error(lhs) {
            return None;
        }
        let (Tree::Select { name, .. } | Tree::Ident { name }) = *self.ast.tree(lhs_tree) else {
            return None;
        };
        let span = self.ast.span(lhs_tree);
        let qual = match (structural, self.tpd.tree(lhs)) {
            (Some(qual), _) => qual,
            (None, &T::Select { qualifier, .. }) => qualifier,
            (None, T::Ident { .. }) => {
                let (prefix, _) = self.u.sym_ref(self.tpd.tpe(lhs))?;
                let class = self.u.this_of(prefix?)?;
                self.build().this(class, span)
            }
            _ => return None,
        };

        let setter = names::name_kinds::setter(self.text(name.name));
        let pre = self.u.widen(self.tpd.tpe(qual));
        let declared = self.u.intern_name(&setter);
        self.u.refinement_or_bound_named(pre, declared)?;
        let qualifier = self.spliced(qual);
        let name = TName { name: self.name(&setter), is_type: false };
        let select = self.ast.node(Tree::Select { qualifier, name });
        self.ast.with_span(select, span);
        Some(select)
    }
}
