// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PatternMatcher.scala
//! The types of the values the pattern matcher tests an extractor's argument patterns on.

use super::super::Typer;
use super::super::exhaustivity::fields::accessor_types;
use super::super::exhaustivity::project::is_case_class_unapply;
use crate::tpd::TNodeId;
use tasty::{ANY, Type, TypeId};

impl Typer<'_> {
    /// Finds the types of the fields of a matched value of type `value` that the `n` argument
    /// patterns of the synthetic extractor `fun` of a Scala 2 case class, a tuple or `Some` among
    /// them, are tested on: `Any` and `Int` of `(l: List[Int], 1)` on an `(Any, Int)`,
    /// `List[A] | List[B]` of `Some(l)` on a `Some[List[A]] | Some[List[B]]`, though the patterns
    /// are typed against `List[Int]` or `List[A | B]` (dotty's `unapplyPlan`). `None` for other
    /// extractors, whose result gives the types the patterns are typed against.
    pub fn component_types(&mut self, fun: TNodeId, value: TypeId, n: usize) -> Option<Vec<TypeId>> {
        let unapply = self.tpd.sym(self.tpd.meth_part(fun))?;
        let owner = self.u.symbol(unapply).owner?;
        if !self.u.is_scala2(owner) || !is_case_class_unapply(self, unapply) {
            return None;
        }
        let widened = self.u.widen(value);
        let stripped = self.strip_named_tuple(widened);
        let mut value = self.dealiased(stripped);
        if matches!(self.u.ty(value), Type::Or(..)) {
            value = self.u.join(value)?;
        }
        let types = accessor_types(self, value).filter(|types| types.len() == n)?;
        Some(types.into_iter().map(|t| if self.is_pattern_bound_ref(t) { ANY } else { t }).collect())
    }
}
