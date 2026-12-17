// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala

use super::{Approx, PartMap};
use crate::types::TypeList;
use crate::{NOTHING, TypeId, Universe};

/// A match type mapped (dotty's `derivedMatchType`): the range over its bound's range, the
/// range from `Nothing` to its bound for a scrutinee that stays open, else the range over its
/// cases.
pub fn map(
    u: &mut Universe,
    bound: TypeId,
    scrutinee: TypeId,
    cases: TypeList,
    v: i8,
    m: &mut PartMap<'_>,
) -> Approx {
    let mapped_bound = m(u, bound, v);
    let scrutinee = m(u, scrutinee, 0);
    let cases = u.types_of(cases).to_vec();
    let cases: Vec<_> = cases.iter().map(|&c| m(u, c, v)).collect();
    derived(u, mapped_bound, scrutinee, &cases, v)
}

/// Derives the match type of the approximated `bound`, `scrutinee` and `cases` (dotty's
/// `derivedMatchType` of an `ApproximatingTypeMap`): the range over the bound's range, the range
/// from `Nothing` to the bound's upper bound for an approximated scrutinee, else the range over
/// the cases. dotty's range for an approximated scrutinee is the bound's bounds (upstream bug 88).
pub fn derived(u: &mut Universe, bound: Approx, scrutinee: Approx, cases: &[Approx], v: i8) -> Approx {
    let lows: Vec<_> = cases.iter().map(|c| c.lo()).collect();
    let highs: Vec<_> = cases.iter().map(|c| c.hi()).collect();

    let Approx::Exact(b) = bound else {
        let lo = u.intern_match(bound.lo(), scrutinee.hi(), &highs);
        let hi = u.intern_match(bound.hi(), scrutinee.hi(), &highs);
        return super::range(u, Approx::Exact(lo), Approx::Exact(hi), v);
    };
    if scrutinee.is_range() {
        let hi = u.bounds(b).map_or(b, |(_, hi)| hi);
        return super::range(u, Approx::Exact(NOTHING), Approx::Exact(hi), v);
    }

    let lo = u.intern_match(b, scrutinee.hi(), &lows);
    let hi = u.intern_match(b, scrutinee.hi(), &highs);
    super::range(u, Approx::Exact(lo), Approx::Exact(hi), v)
}
