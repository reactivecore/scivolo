// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//   compiler/src/dotty/tools/dotc/transform/PickleQuotes.scala
//! Selections of a member that the pickled type of a quote's hole lacks.

use super::Unpickler;
use crate::tpd::{TNodeId, Tree as T};
use tasty::{NodeId, Type, TypeId};

impl Unpickler<'_> {
    /// Makes selection `id` of a term of `qual`, of type `prefix`, without its symbol if `qual`
    /// holds a hole: the pickle gives a hole of type `Enumeration#Value` the intersection of the
    /// parents of `Value` (`getPicklableHoleType`), which lacks `id`; the tree filling the hole
    /// gives the member; until then it is one of a refinement, of type `Any`. `None` for another
    /// qualifier or a signed name, whose class the pickle names.
    pub fn hole_selection(&mut self, id: NodeId, qual: TNodeId, prefix: TypeId) -> Option<TNodeId> {
        let holes = self.holes.as_ref()?;
        let holds_hole = self.tpd.exists(qual, |t| holes.iter().any(|h| h.node == t));
        if !holds_hole || self.signature(id).is_some() {
            return None;
        }
        let name = self.name(id);
        let member = self.u.intern_name(&name);
        let refined = self.u.intern_type(Type::Refined(prefix, member, tasty::ANY));
        let tpe = self.u.intern_type(Type::TermRef(refined, member));
        let name = self.tname(id, false);
        Some(self.bare(T::Select { qualifier: qual, name }, Some(tpe), None))
    }
}
