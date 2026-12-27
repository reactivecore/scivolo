// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//! Whether a pattern's type is the selector's type for some type parameters (dotty's
//! `refineUsingParent`).

use super::projection::Projected;
use crate::typer::Typer;
use crate::typer::narrowing::ConstraintMark;
use tasty::{SymbolId, Type, TypeId, Universe};

/// An application `F[A]` of an abstract type constructor in a selector's type.
struct Application {
    tpe: TypeId,
    /// The bounds of the types it may be.
    bounds: TypeId,
    /// The variable in its place.
    var: TypeId,
}

impl Typer<'_> {
    /// Determines whether the type of pattern `projected` conforms to `target` for some types in
    /// place of `target`'s type parameters and abstract types within their bounds, as `Own` with
    /// `Own extends Txn[Own] & Exp[Own]` to `Exp[A]` for `A <: Txn[A]`, but not an `Exp[AnyRef]`;
    /// an application of an abstract type constructor stands for any type, as `Int` for `F[A]`.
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

        let applied = self.applications_of(&abstracts, target);
        let vars: Vec<TypeId> = abstracts.iter().map(|_| self.constraint.fresh(self.u)).collect();
        let applied: Vec<Application> = applied
            .into_iter()
            .map(|(tpe, bounds)| Application { tpe, bounds, var: self.constraint.fresh(self.u) })
            .collect();
        let instantiate = |t: &mut Self, tpe: TypeId| {
            t.u.map_type(tpe, &mut |u, part| {
                if let Some(a) = applied.iter().find(|a| a.tpe == part) {
                    return Some(a.var);
                }
                let (_, s) = u.sym_ref(part)?;
                abstracts.iter().position(|&a| a == s).map(|i| vars[i])
            })
        };
        for (&s, &v) in abstracts.iter().zip(&vars) {
            let info = self.u.info(s);
            let info = instantiate(self, info);
            self.bound_variable(v, info);
        }
        for a in &applied {
            let bounds = instantiate(self, a.bounds);
            self.bound_variable(a.var, bounds);
        }
        let target = instantiate(self, target);
        let fits = self.conforms(tested, target);

        before.rollback(self);
        fits
    }

    /// Bounds variable `v` by `info` if that is bounds.
    fn bound_variable(&mut self, v: TypeId, info: TypeId) {
        if let Some((lo, hi)) = self.u.bounds(info) {
            self.constraint.declare(self.u, v, lo, hi);
            let _ = self.conforms(lo, v) && self.conforms(v, hi);
        }
    }

    /// Collects the applications of `abstracts` in `target` and in their bounds, as `F[A]`, each
    /// with the bounds of the types it may be: those of `F` for any arguments, as
    /// `Nothing .. Seq[?]` for `F[X] <: Seq[X]` (dotty's `approximateParent`).
    fn applications_of(&mut self, abstracts: &[SymbolId], target: TypeId) -> Vec<(TypeId, TypeId)> {
        let mut found: Vec<(TypeId, TypeId)> = Vec::new();
        let infos: Vec<TypeId> = abstracts.iter().map(|&s| self.u.info(s)).collect();
        for tpe in infos.into_iter().chain([target]) {
            self.u.any_part_mut(tpe, &mut |u, part| {
                let Some((tycon, n)) = u.applied(part).map(|(c, args)| (c, args.len())) else { return false };
                let s = u.sym_ref(tycon).map(|(_, s)| s).filter(|s| abstracts.contains(s));
                if let Some(s) = s.filter(|_| found.iter().all(|f| f.0 != part)) {
                    let info = u.info(s);
                    found.push((part, bounds_for_any_arguments(u, info, n)));
                }
                false
            });
        }
        found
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

/// The bounds `info` of a type constructor applied to `n` wildcards.
fn bounds_for_any_arguments(u: &mut Universe, info: TypeId, n: usize) -> TypeId {
    let info = u.lambda_bounds(info);
    let Some((lo, hi)) = u.bounds(info) else { return info };
    let wildcard = u.intern_type(Type::Wildcard(None));
    let mut applied = |bound: TypeId| match u.lambda(bound).is_some() {
        true => {
            let applied = u.intern_applied(bound, &vec![wildcard; n]);
            u.beta_reduced(applied)
        }
        false => bound,
    };
    let (lo, hi) = (applied(lo), applied(hi));
    u.intern_type(Type::Bounds(lo, hi))
}
