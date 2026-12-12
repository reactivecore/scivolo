// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/localopt/DropForMap.scala

use super::Typer;
use crate::tpd::{Mark, TNodeId, Tree as T};
use names::nme;

impl Typer<'_> {
    /// Marks call `apply` of a `for`'s generator followed by several value definitions when the
    /// receiver's `map` alternatives differ in result type, as `Map#map`, for which `DropForMap`
    /// warns that the result type may change in 3.8 (dotty's `DropForMap.transformApply`).
    pub fn mark_tupling_map(&mut self, apply: TNodeId) {
        let mut fun = apply;
        while let T::Apply { fun: f, .. } | T::TypeApply { fun: f, .. } = *self.tpd.tree(fun) {
            fun = f;
        }
        let T::Select { qualifier, .. } = *self.tpd.tree(fun) else { return };
        let coll = self.tpd.tpe(qualifier);

        let mut results = Vec::new();
        for m in self.non_private_members(coll, nme::MAP) {
            let info = self.u.member_info(coll, m);
            results.push(self.final_result(info));
        }

        let Some((&head, tail)) = results.split_first() else { return };
        if tail.iter().any(|&r| !self.u.is_subtype(r, head) || !self.u.is_subtype(head, r)) {
            self.tpd.mark(apply, Mark::TuplingMap);
        }
    }
}
