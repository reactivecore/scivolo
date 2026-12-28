// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The reachability of a case by the types the earlier cases cover (dotty's `intersect` and
//! `isSubspace` of `Typ` spaces).

use super::super::Typer;
use super::literals::{CoveredType, Literals};
use super::projection::Projected;
use super::{Prev, Verdict};
use tasty::{Type, TypeId};

impl Typer<'_> {
    /// Decides case pattern `projected` on a selector of type `target`, `nullable` or not, by the
    /// types the earlier cases `prev` cover, and records what it covers unless it is `partial`.
    pub fn type_verdict(
        &mut self,
        projected: Projected,
        target: TypeId,
        nullable: bool,
        partial: bool,
        prev: &mut Prev,
    ) -> Verdict {
        let covered = match projected {
            Projected::Typed(t) => self.covered(t, target).map(Projected::Typed),
            Projected::Prod(p) => match self.covered_product(p, target) {
                Some(p) => Some(Projected::Prod(p)),
                None => return Verdict::Unknown,
            },
            Projected::Wildcard => {
                let verdict = self.wildcard_verdict(target, nullable, prev);
                if !partial {
                    prev.types.push(CoveredType::new(self, target));
                    prev.null = true;
                }
                return verdict;
            }
            Projected::Null => {
                prev.null |= !partial;
                return Verdict::Unknown;
            }
            Projected::Other => return Verdict::Unknown,
        };

        let verdict = if prev.types.is_empty() && prev.prods.is_empty() && covered.is_none() {
            Verdict::Defer
        } else if covered.as_ref().is_none_or(|k| self.is_space_covered(k, prev)) {
            Verdict::Unreachable
        } else {
            Verdict::Reachable
        };
        match covered {
            Some(Projected::Typed(k)) if !partial => prev.types.push(CoveredType::new(self, k)),
            Some(Projected::Prod(p)) if !partial => prev.prods.push(p),
            _ => {}
        }
        verdict
    }

    /// Decides a wildcard or variable pattern on a selector of type `target`, `nullable` or not:
    /// unreachable if earlier cases `prev` cover all values, unreachable but for `null` if they
    /// cover all but `null` and that was not reported before.
    fn wildcard_verdict(&mut self, target: TypeId, nullable: bool, prev: &Prev) -> Verdict {
        if !self.is_covered_by(target, &prev.types) {
            return Verdict::Reachable;
        }
        let typed_null = self.explicit_nulls && prev.types.iter().any(|p| self.has_null_explicitly(p.tpe));
        if prev.null || typed_null || !nullable {
            Verdict::Unreachable
        } else if !prev.had_null_only {
            Verdict::OnlyNull
        } else {
            Verdict::Reachable
        }
    }

    /// The values of type `curr` that the selector's type `target` has (dotty's `intersect` of two
    /// types), a union `curr` or `target` by each operand; none if the two are disjoint.
    pub fn covered(&mut self, curr: TypeId, target: TypeId) -> Option<TypeId> {
        let parts = match (*self.u.ty(curr), *self.u.ty(target)) {
            (Type::Or(a, b, soft), _) => Some(((a, target), (b, target), soft)),
            (_, Type::Or(a, b, soft)) => Some(((curr, a), (curr, b), soft)),
            _ => None,
        };
        if let Some(((a, ta), (b, tb), soft)) = parts {
            return match (self.covered(a, ta), self.covered(b, tb)) {
                (Some(a), Some(b)) => Some(self.u.intern_type(Type::Or(a, b, soft))),
                (a, b) => a.or(b),
            };
        }
        if self.u.is_subtype(curr, target) {
            return Some(curr);
        }
        if self.u.is_subtype(target, curr) {
            return Some(target);
        }
        if !self.may_equal_primitive(curr, target) && self.u.provably_disjoint(curr, target) {
            return None;
        }
        Some(self.u.intern_type(Type::And(curr, target)))
    }

    /// Whether values of `a` and `b` may be equal though their types are disjoint: both of
    /// numeric value classes, or one of a primitive value class and the other of its box; a
    /// singleton by its underlying type.
    pub fn may_equal_primitive(&mut self, a: TypeId, b: TypeId) -> bool {
        let (a, b) = (self.u.widen(a), self.u.widen(b));
        let (Some(ca), Some(cb)) = (self.u.class_symbol(a), self.u.class_symbol(b)) else { return false };
        let u = &*self.u;
        let boxes = |p, q| u.boxed_class_name(p).is_some_and(|n| u.has_full_name(q, &n));
        u.is_numeric_value_class(ca) && u.is_numeric_value_class(cb) || boxes(ca, cb) || boxes(cb, ca)
    }

    /// Whether type `k` is covered by one of `prevs`, a union by covering each operand.
    pub fn is_covered_by(&mut self, k: TypeId, prevs: &[CoveredType]) -> bool {
        let literals = Literals::of_type(self, k);
        if prevs.iter().any(|p| p.literals.may_overlap(&literals) && self.u.is_subtype(k, p.tpe)) {
            return true;
        }
        let dealiased = self.dealiased(k);
        match *self.u.ty(dealiased) {
            Type::Or(a, b, _) => self.is_covered_by(a, prevs) && self.is_covered_by(b, prevs),
            _ => self.is_boolean_covered(dealiased, prevs),
        }
    }
}
