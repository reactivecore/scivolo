// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Intersections and unions of approximated types.

use tasty::{ANY, NOTHING, Type, TypeId, Universe};

/// Intersects the approximated types `a` and `b` (dotty's `approxAnd`): with a wildcard among them
/// by a wildcard, a side that is none taken as an upper bound.
pub fn approx_and(u: &mut Universe, a: TypeId, b: TypeId) -> TypeId {
    let (wild_a, wild_b) = (wild_bounds(u, a), wild_bounds(u, b));
    if wild_a.is_none() && wild_b.is_none() {
        return if a == b { a } else { u.intern_type(Type::And(a, b)) };
    }
    let (lo_a, hi_a) = wild_a.unwrap_or((NOTHING, a));
    let (lo_b, hi_b) = wild_b.unwrap_or((NOTHING, b));
    let (lo, hi) = (both(u, lo_a, lo_b), both(u, hi_a, hi_b));
    wildcard_within(u, lo, hi)
}

/// Unites the approximated types `a` and `b`, softly if `soft` (dotty's `approxOr`): with a wildcard
/// among them by a wildcard within the union of their bounds, so above what both have as a lower
/// bound.
pub fn approx_or(u: &mut Universe, a: TypeId, b: TypeId, soft: bool) -> TypeId {
    let (wild_a, wild_b) = (wild_bounds(u, a), wild_bounds(u, b));
    if wild_a.is_none() && wild_b.is_none() {
        return u.intern_type(Type::Or(a, b, soft));
    }
    let (lo_a, hi_a) = wild_a.unwrap_or((a, a));
    let (lo_b, hi_b) = wild_b.unwrap_or((b, b));
    let lo = both(u, lo_a, lo_b);
    let hi = match () {
        () if hi_a == ANY || hi_b == ANY => ANY,
        () if hi_a == hi_b || hi_b == NOTHING => hi_a,
        () if hi_a == NOTHING => hi_b,
        () => u.intern_type(Type::Or(hi_a, hi_b, soft)),
    };
    wildcard_within(u, lo, hi)
}

/// Builds the wildcard between `lo` and `hi`.
pub fn wildcard_within(u: &mut Universe, lo: TypeId, hi: TypeId) -> TypeId {
    let bounds = u.intern_type(Type::Bounds(lo, hi));
    u.intern_type(Type::Wildcard(Some(bounds)))
}

/// Reads the bounds of `t` if it is a wildcard.
fn wild_bounds(u: &Universe, t: TypeId) -> Option<(TypeId, TypeId)> {
    let Type::Wildcard(bounds) = *u.ty(t) else { return None };
    Some(bounds.and_then(|b| u.bounds(b)).unwrap_or((NOTHING, ANY)))
}

/// Intersects bounds `a` and `b`.
fn both(u: &mut Universe, a: TypeId, b: TypeId) -> TypeId {
    match () {
        () if a == NOTHING || b == NOTHING => NOTHING,
        () if a == b || b == ANY => a,
        () if a == ANY => b,
        () => u.intern_type(Type::And(a, b)),
    }
}
