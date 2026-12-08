// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Refinements on the right of a comparison (dotty's `compareRefined`).

use super::Cmp;
use super::refs::Meaning;
use crate::types::{NameId, Type, TypeId};

/// How many unions and bounds `contains_and` looks through.
const MAX_AND_DEPTH: usize = 16;

impl Cmp<'_> {
    /// `a <:` refinement `b` of `parent`: where `a` may hold an intersection and `b` has several
    /// refinements, `b` split into an intersection of its refinements, each of the class it
    /// refines; else `parent` and the refined member, else `fourthTry` (dotty's
    /// `compareRefined`, which tries `fourthTry` first for one refinement).
    pub fn compare_refined(&mut self, a: TypeId, b: TypeId, parent: TypeId) -> bool {
        if matches!(self.u.ty(parent), Type::Refined(..) | Type::And(..))
            && self.contains_and(a, MAX_AND_DEPTH)
        {
            let decomposed = self.decompose_refinements(b, &mut Vec::new());
            return self.recur(a, decomposed);
        }
        self.recur(a, parent) && self.has_matching_member(a, b) || self.fourth_try(a, b)
    }

    /// `t` as the intersection of its refinements, each applied alone to the class or
    /// intersection operand it refines (dotty's `decomposeRefinements`).
    fn decompose_refinements(&mut self, t: TypeId, refines: &mut Vec<(NameId, TypeId)>) -> TypeId {
        match *self.u.ty(t) {
            Type::Refined(parent, name, info) => {
                refines.insert(0, (name, info));
                self.decompose_refinements(parent, refines)
            }
            Type::And(x, y) => {
                let x = self.decompose_refinements(x, &mut refines.clone());
                let y = self.decompose_refinements(y, refines);
                self.u.intern_type(Type::And(x, y))
            }
            _ => {
                let parts: Vec<TypeId> =
                    refines.iter().map(|&(n, i)| self.u.intern_type(Type::Refined(t, n, i))).collect();
                parts.into_iter().reduce(|x, y| self.u.intern_type(Type::And(x, y))).unwrap_or(t)
            }
        }
    }

    /// Tells whether comparing `t` on the left can lead to an `either`: it is an intersection or
    /// holds one in a union or an upper bound, looked through `depth` deep (dotty's `containsAnd`).
    fn contains_and(&mut self, t: TypeId, depth: usize) -> bool {
        if depth == 0 {
            return false;
        }
        match *self.u.ty(t) {
            Type::And(..) => true,
            Type::Or(x, y, _) => self.contains_and(x, depth - 1) || self.contains_and(y, depth - 1),
            Type::Var(v) => {
                let (_, hi) = self.vars.bounds(v);
                self.contains_and(hi, depth - 1)
            }
            Type::TypeRef(..) | Type::Sym(..) => match self.named(t).map(|n| n.meaning) {
                Some(Meaning::Abstract(_, hi) | Meaning::Alias(hi)) => self.contains_and(hi, depth - 1),
                _ => false,
            },
            _ => false,
        }
    }
}
