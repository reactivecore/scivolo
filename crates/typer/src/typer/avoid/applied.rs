// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Applications of approximated constructors or arguments (dotty's `derivedAppliedType` of an
//! `ApproximatingTypeMap`).

use super::Avoid;
use crate::typer::Typer;
use crate::typer::approx::{self, Approx};
use tasty::{TypeId, Universe};

impl Avoid<'_> {
    /// Approximates application `tpe` of `tycon` to `args`: at a positive variance, an alias that
    /// cannot take a wildcard for an approximated argument by its right-hand side, as `Lam[x.H]` of
    /// `type Lam[X] = Cell[List[X]]` by `Cell[? <: List[Any]]`, where dotty gives the unsound
    /// `Cell[List[?]]` (docs/upstream-bugs.md, 67).
    pub fn applied(
        self,
        t: &mut Typer,
        tpe: TypeId,
        (tycon, args): (TypeId, &[TypeId]),
        v: i8,
    ) -> Option<Approx> {
        let c = self.at(t, tycon, v)?;
        let variances = t.u.tycon_variances(tycon, args.len());
        let mut mapped = Vec::with_capacity(args.len());
        for (&arg, &pv) in args.iter().zip(&variances) {
            let av = t.u.arg_variance(arg, pv, v);
            mapped.push(self.at(t, arg, av)?);
        }

        if v > 0 && mapped.iter().any(|a| a.is_range()) {
            let wild: Vec<TypeId> = mapped.iter().map(|a| a.to_bounds(t.u)).collect();
            let dealiased = t.u.dealias(tpe);
            if dealiased != tpe && t.is_unreducible_wild(tycon, &wild) {
                return self.at(t, dealiased, v);
            }
        }

        let applied = approx::applied(t.u, c, &mapped, &variances, v);
        Some(if c == Approx::Exact(tycon) { applied } else { reduced(t.u, applied) })
    }
}

/// Reduces both ends of `a` where it applies a type lambda or `Nothing` (dotty's `appliedTo` of
/// an `HKTypeLambda` and of `Nothing`).
fn reduced(u: &mut Universe, a: Approx) -> Approx {
    let reduce = |u: &mut Universe, t: TypeId| match u.applied(t) {
        Some((tasty::NOTHING, _)) => tasty::NOTHING,
        _ => u.beta_reduced(t),
    };
    match a {
        Approx::Exact(t) => Approx::Exact(reduce(u, t)),
        Approx::Range(lo, hi) => Approx::Range(reduce(u, lo), reduce(u, hi)),
    }
}
