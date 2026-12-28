// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! Which earlier cases cover an extractor pattern or a `Boolean` (dotty's `intersect`,
//! `isSubspace` and `minus` of `Prod` spaces, `decompose` of `Boolean`).

use super::super::Typer;
use super::Prev;
use super::literals::CoveredType;
use super::projection::{Prod, Projected};
use tasty::tags::{FALSEconst, TRUEconst};
use tasty::{Type, TypeId};

impl Typer<'_> {
    /// Gives the part of extractor pattern `p` that matches values of the selector's type
    /// `target` (dotty's `intersect` of a `Prod` and a `Typ`); none if the types are disjoint.
    pub fn covered_product(&mut self, p: Prod, target: TypeId) -> Option<Prod> {
        if self.u.is_subtype(p.tpe, target) || self.u.is_subtype(target, p.tpe) {
            return Some(p);
        }
        if !self.may_equal_primitive(p.tpe, target) && self.u.provably_disjoint(p.tpe, target) {
            return None;
        }
        let tpe = self.u.intern_type(Type::And(p.tpe, target));
        Some(Prod { tpe, ..p })
    }

    /// Whether earlier cases `prev` cover `space`: a type as `is_covered_by`, an extractor
    /// pattern by a typed case of a supertype or by one extractor pattern of the same `unapply`
    /// whose arguments cover its own.
    pub fn is_space_covered(&mut self, space: &Projected, prev: &Prev) -> bool {
        match space {
            Projected::Typed(k) => self.is_covered_by(*k, &prev.types),
            Projected::Prod(p) => {
                prev.types.iter().any(|t| self.u.is_subtype(p.tpe, t.tpe))
                    || prev.prods.iter().any(|q| self.is_product_covered(p, q))
            }
            _ => false,
        }
    }

    /// Whether extractor pattern `q` covers `p`: the same stable `unapply`, and each argument
    /// pattern of `q` covers that of `p` (dotty's `minus` of two `Prod`s being empty).
    fn is_product_covered(&mut self, p: &Prod, q: &Prod) -> bool {
        let same = p.fun.is_some() && p.fun == q.fun && p.args.len() == q.args.len();
        same && p.args.iter().zip(&q.args).all(|(a, b)| self.is_arg_covered(a, b))
    }

    /// Whether argument pattern `b` covers argument pattern `a` of the same position.
    fn is_arg_covered(&mut self, a: &Projected, b: &Projected) -> bool {
        match (a, b) {
            (_, Projected::Wildcard) | (Projected::Null, Projected::Null) => true,
            (Projected::Typed(x), Projected::Typed(y)) => {
                let covered = CoveredType::new(self, *y);
                self.is_covered_by(*x, &[covered])
            }
            (Projected::Prod(p), Projected::Typed(y)) => self.u.is_subtype(p.tpe, *y),
            (Projected::Prod(p), Projected::Prod(q)) => self.is_product_covered(p, q),
            _ => false,
        }
    }

    /// Whether `k` is `Boolean` and `prevs` cover both `true` and `false` (dotty's `decompose`).
    pub fn is_boolean_covered(&mut self, k: TypeId, prevs: &[CoveredType]) -> bool {
        let boolean = self.boolean();
        if matches!(self.u.ty(k), Type::Constant(..)) || !self.u.is_subtype(k, boolean) {
            return false;
        }
        if !self.u.is_subtype(boolean, k) {
            return false;
        }
        [TRUEconst, FALSEconst].into_iter().all(|tag| {
            let constant = self.u.intern_type(Type::Constant(tag, 0));
            prevs.iter().any(|p| self.u.is_subtype(constant, p.tpe))
        })
    }
}
