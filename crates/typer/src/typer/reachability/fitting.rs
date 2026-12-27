// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//! Whether a pattern's type is the selector's type for some type parameters (dotty's
//! `refineUsingParent`).

use super::projection::Projected;
use crate::typer::Typer;
use crate::typer::narrowing::ConstraintMark;
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Determines whether the type of pattern `projected` conforms to `target` for some types in
    /// place of `target`'s type parameters and abstract types within their bounds, as `Own` with
    /// `Own extends Txn[Own] & Exp[Own]` to `Exp[A]` for `A <: Txn[A]`, but not an `Exp[AnyRef]`.
    /// True for a pattern without a type of its own.
    pub fn may_fit(&mut self, projected: &Projected, target: TypeId) -> bool {
        let tested = match projected {
            Projected::Typed(t) => *t,
            Projected::Prod(p) => p.tpe,
            _ => return true,
        };
        let tested = self.erased_pattern_type(tested, Type::Wildcard(None));
        let abstracts = self.abstract_types_of(target);
        let before = ConstraintMark::take(self);

        let vars: Vec<TypeId> = abstracts.iter().map(|_| self.constraint.fresh(self.u)).collect();
        let instantiate = |t: &mut Self, tpe: TypeId| {
            t.u.map_type(tpe, &mut |u, part| {
                let (_, s) = u.sym_ref(part)?;
                abstracts.iter().position(|&a| a == s).map(|i| vars[i])
            })
        };
        for (&s, &v) in abstracts.iter().zip(&vars) {
            let info = self.u.info(s);
            let info = instantiate(self, info);
            if let Some((lo, hi)) = self.u.bounds(info) {
                self.constraint.declare(self.u, v, lo, hi);
                let _ = self.conforms(lo, v) && self.conforms(v, hi);
            }
        }
        let target = instantiate(self, target);
        let fits = self.conforms(tested, target);

        before.rollback(self);
        fits
    }

    /// Collects the type parameters and abstract types `tpe` and their bounds refer to.
    fn abstract_types_of(&mut self, tpe: TypeId) -> Vec<SymbolId> {
        let mut found: Vec<SymbolId> = Vec::new();
        let mut open = vec![tpe];
        while let Some(t) = open.pop() {
            self.u.any_part_mut(t, &mut |u, part| {
                let abstract_type =
                    u.sym_ref(part).map(|(_, s)| s).filter(|&s| !u.is_class(s) && !found.contains(&s));
                if let Some(s) = abstract_type {
                    let info = u.info(s);
                    if u.bounds(info).is_some() {
                        found.push(s);
                        open.push(info);
                    }
                }
                false
            });
        }
        found
    }
}
