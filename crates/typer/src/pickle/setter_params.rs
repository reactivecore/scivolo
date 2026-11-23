// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreePickler.scala

use super::TreePickler;
use crate::tpd::{TNodeId, Tree};
use tasty::TypeId;

impl TreePickler<'_> {
    /// Finds the annotation tree of `annotated` that the type tree pickled, a synthetic one of no
    /// extent at the start of a value definition (its setter's parameter), takes from that
    /// definition's type tree; marks the type keyed as told by its place.
    pub fn setter_param_annotation(&mut self, annotated: TypeId) -> Option<TNodeId> {
        let tpt = self.type_tree?;
        let at = self.tpd.span(tpt);
        if !at.exists() || at.start() != at.end() {
            return None;
        }

        let mut todo = vec![self.root];
        while let Some(t) = todo.pop() {
            if let Tree::ValDef { tpt: def_tpt, .. } = *self.tpd.tree(t)
                && def_tpt != tpt
                && self.tpd.span(t).start() == at.start()
                && self.tpd.get(def_tpt).tpe == Some(annotated)
                && let Some(tree) = self.annotation_of(def_tpt)
            {
                self.keyed_by_place = true;
                return Some(tree);
            }
            todo.extend(self.tpd.children(t));
        }
        None
    }
}
