// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Types without skolems.

use tasty::approx::{self, Approx};
use tasty::{NOTHING, Type, TypeId, Universe};

/// Approximates `t` by a type without skolems: a skolem by its type where it occurs covariantly,
/// by `Nothing & ` its type contravariantly, by a wildcard up to its type as an invariant type
/// argument, a member selected on it by its alias or bounds (dotty's `deskolemized`).
pub fn deskolemized(u: &mut Universe, t: TypeId) -> TypeId {
    if has_skolem(u, t) { deskolemized_at(u, t, 1).hi() } else { t }
}

fn deskolemized_at(u: &mut Universe, t: TypeId, v: i8) -> Approx {
    match *u.ty(t) {
        Type::Skolem(_, info) => {
            let hi = deskolemized_at(u, info, 1);
            approx::range(u, Approx::Exact(NOTHING), hi, v)
        }
        _ => approx::map_over(u, t, v, &mut deskolemized_at),
    }
}

/// `t` with each skolem replaced by its type (as dotty's `TreePickler` writes it); `None` unless
/// that is also `t` approximated covariantly.
pub fn skolems_widened(u: &mut Universe, t: TypeId) -> Option<TypeId> {
    let widened = u.map_type(t, &mut |u, x| match *u.ty(x) {
        Type::Skolem(_, info) => Some(info),
        _ => None,
    });
    (deskolemized(u, t) == widened).then_some(widened)
}

/// Whether `t` has a skolem in it.
pub fn has_skolem(u: &Universe, t: TypeId) -> bool {
    u.any_part(t, &mut |u, part| matches!(u.ty(part), Type::Skolem(..)))
}
