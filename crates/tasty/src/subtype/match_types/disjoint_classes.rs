// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Whether two classes provably have no common instance (dotty's `provablyDisjointClasses`).

use super::super::Cmp;
use crate::SymbolId;
use crate::tags::{OBJECT, TRAIT};

impl Cmp<'_> {
    /// Whether classes `c1` and `c2` have no common instance (dotty's `provablyDisjointClasses`
    /// without the decomposition of sealed classes).
    pub fn disjoint_classes(&mut self, c1: SymbolId, c2: SymbolId) -> bool {
        if self.u.may_derive_from(c1, c2) || self.u.may_derive_from(c2, c1) {
            return false;
        }
        let is_final =
            |s: &mut Self, c: SymbolId| s.u.is_class_final_as_in_jdk(c) || s.u.symbol(c).flags.has(OBJECT);
        if is_final(self, c1) || is_final(self, c2) {
            return true;
        }
        let (Some(b1), Some(b2)) = (self.smallest_non_trait_base(c1), self.smallest_non_trait_base(c2))
        else {
            return false;
        };
        !(self.u.may_derive_from(b1, b2) || self.u.may_derive_from(b2, b1))
    }

    fn smallest_non_trait_base(&mut self, c: SymbolId) -> Option<SymbolId> {
        self.u.linearization(c).into_iter().find(|&b| !self.u.symbol(b).flags.has(TRAIT))
    }
}
