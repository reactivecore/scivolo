// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Whether two classes provably have no common instance (dotty's `provablyDisjointClasses`).

use super::super::Cmp;
use crate::SymbolId;
use crate::tags::{OBJECT, SEALED, TRAIT};
use crate::types::Type;

impl Cmp<'_> {
    /// Decides whether classes `c1` and `c2` have no common instance (dotty's
    /// `provablyDisjointClasses`):
    /// - not if one derives from the other;
    /// - if one is final or an object, or their smallest base classes that are no traits are
    ///   unrelated, as `class A` and `class B` or traits extending them;
    /// - else if one is sealed, if each of its children is disjoint from the other, as
    ///   `sealed trait S[n]` without children and `sealed trait Z`.
    ///
    /// Refuses to decompose a sealed class with an anonymous or local child, or with children not
    /// known yet, as dotty does the former.
    pub fn disjoint_classes(&mut self, c1: SymbolId, c2: SymbolId) -> bool {
        if self.u.may_derive_from(c1, c2) || self.u.may_derive_from(c2, c1) {
            return false;
        }
        let is_final =
            |s: &mut Self, c: SymbolId| s.u.is_class_final_as_in_jdk(c) || s.u.symbol(c).flags.has(OBJECT);
        if is_final(self, c1) || is_final(self, c2) {
            return true;
        }
        if let (Some(b1), Some(b2)) = (self.smallest_non_trait_base(c1), self.smallest_non_trait_base(c2))
            && !(self.u.may_derive_from(b1, b2) || self.u.may_derive_from(b2, b1))
        {
            return true;
        }

        if let Some(children) = self.decomposed(c1) {
            return children.into_iter().all(|c| self.disjoint_classes(c, c2));
        }
        match self.decomposed(c2) {
            Some(children) => children.into_iter().all(|c| self.disjoint_classes(c1, c)),
            None => false,
        }
    }

    fn smallest_non_trait_base(&mut self, c: SymbolId) -> Option<SymbolId> {
        self.u.linearization(c).into_iter().find(|&b| !self.u.symbol(b).flags.has(TRAIT))
    }

    /// The classes of the children of sealed class `c` other than `c` (dotty's `decompose`);
    /// `None` if `c` is not sealed, has an anonymous child (dotty's `hasAnonymousChild`) or a child
    /// whose class is not one class, or its children are unknown.
    fn decomposed(&mut self, c: SymbolId) -> Option<Vec<SymbolId>> {
        if !self.u.symbol(c).flags.has(SEALED) {
            return None;
        }
        let children = self.u.queried_children(c)?;
        if children.contains(&c) {
            return None;
        }
        let classes: Option<Vec<SymbolId>> =
            children.into_iter().map(|child| self.child_class(child)).collect();
        Some(classes?.into_iter().filter(|&k| k != c).collect())
    }

    /// The class of child `child`: itself if it is a class, else the class of its value's type,
    /// as an object's or an enum case's.
    fn child_class(&mut self, child: SymbolId) -> Option<SymbolId> {
        if self.u.is_class(child) {
            return Some(child);
        }
        let info = self.u.info(child);
        let info = self.u.widen(info);
        let info = self.u.dealias(info);
        if matches!(self.u.ty(info), Type::And(..) | Type::Or(..) | Type::Refined(..)) {
            return None;
        }
        self.u.class_symbol(info)
    }
}
