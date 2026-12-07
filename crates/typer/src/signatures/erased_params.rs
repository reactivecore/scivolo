// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//! The types of a method's signature with its type parameters replaced by their bounds, as
//! erasure sees them.

use tasty::{Binder, Type, TypeId, Universe};

/// Determines the upper bound of type parameter bounds `b`, `b` itself if it is no bounds.
pub fn upper_bound(u: &Universe, b: TypeId) -> TypeId {
    u.bounds(b).map_or(b, |(_, hi)| hi)
}

/// `t` with references to the type parameters of polymorphic types `bounds` replaced by their
/// upper bounds, as erasure sees them, through bounds of bounds, as `DD[Y] <: CC[Y]` by
/// `CC[X] <: Iterable[X]`; a parameter within its own bound, as `A <: Comparable[A]`, is kept.
fn bounded(u: &mut Universe, t: TypeId, bounds: &[(Binder, Vec<TypeId>)]) -> TypeId {
    bounded_outside(u, t, bounds, &mut Vec::new())
}

/// `bounded` of `t` within the bounds of the parameters `entered`, which it keeps.
fn bounded_outside(
    u: &mut Universe,
    t: TypeId,
    bounds: &[(Binder, Vec<TypeId>)],
    entered: &mut Vec<(Binder, u32)>,
) -> TypeId {
    u.map_type(t, &mut |u, x| {
        let (b, i) = u.param_ref(x)?;
        let his = &bounds.iter().find(|(binder, _)| *binder == b)?.1;
        let hi = *his.get(i as usize)?;
        if entered.contains(&(b, i)) {
            return Some(x);
        }
        entered.push((b, i));
        let bounded = bounded_outside(u, hi, bounds, entered);
        entered.pop();
        Some(bounded)
    })
}

/// Rewrites type `t` of a method's signature as erasure sees it: a reference to a type parameter
/// of polymorphic types `bounds` as its upper bound, one within `t` as a wildcard of that bound, an
/// application of one within `t` (`F[Int]`) as a wildcard of its bound applied (dotty's
/// `translucentSuperType`), which keeps an array of it generic if no JVM array holds that.
pub fn to_erase(u: &mut Universe, t: TypeId, bounds: &[(Binder, Vec<TypeId>)]) -> TypeId {
    if u.param_ref(t).is_some() {
        return bounded(u, t, bounds);
    }
    wildcards(u, t, bounds, true)
}

/// `t` with the references to type parameters of `bounds` as wildcards of their bounds, and if
/// `reduce` their applications as wildcards of their bounds applied, once, as an application in
/// its own bound (`CC[X] <: Ops[X, CC, CC[X]]`) is not applied again.
fn wildcards(u: &mut Universe, t: TypeId, bounds: &[(Binder, Vec<TypeId>)], reduce: bool) -> TypeId {
    u.map_type(t, &mut |u, x| {
        if reduce
            && let Some((tycon, args)) = u.applied(x).map(|(c, a)| (c, a.to_vec()))
            && u.param_ref(tycon).is_some()
            && let hi = bounded(u, tycon, bounds)
            && u.lambda(hi).is_some()
        {
            let applied = u.intern_applied(hi, &args);
            let reduced = u.beta_reduced(applied);
            let reduced = wildcards(u, reduced, bounds, false);
            let hi = u.bounds(reduced).map_or(reduced, |(_, hi)| hi);
            return Some(u.intern_type(Type::Bounds(tasty::NOTHING, hi)));
        }
        u.param_ref(x)?;
        let hi = bounded(u, x, bounds);
        Some(u.intern_type(Type::Bounds(tasty::NOTHING, hi)))
    })
}
