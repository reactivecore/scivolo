// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Substituters.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Skolems of unions whose parts became equal, as `(?1 : W[T] | W[T])` for the argument
//! `if c then of(1) else of(2)`.

use tasty::{Type, TypeId, Universe};

/// Maps the parts of union `t` by `f`, a part that is a union in the same way, keeping a union of
/// equal parts.
pub fn map_union_parts(
    u: &mut Universe,
    t: TypeId,
    f: &mut dyn FnMut(&mut Universe, TypeId) -> TypeId,
) -> TypeId {
    let Type::Or(a, b, soft) = *u.ty(t) else { return f(u, t) };
    let (a, b) = (map_union_parts(u, a, f), map_union_parts(u, b, f));
    u.intern_type(Type::Or(a, b, soft))
}

/// Replaces each skolem in `t` of a union with equal parts by a new one of the union without the
/// repeated parts. dotty does so where it maps a type with a parameter clause (`SubstBindingMap`
/// of `newLikeThis`) or instantiates a type variable, but not where it simplifies another type.
pub fn joined_skolems(u: &mut Universe, t: TypeId) -> TypeId {
    u.map_type(t, &mut |u, part| {
        let Type::Skolem(_, info) = *u.ty(part) else { return None };
        let joined = without_repeated_parts(u, info);
        (joined != info).then(|| u.fresh_skolem(joined))
    })
}

/// Whether a skolem in `t` stands for a union with equal parts.
pub fn has_repeated_union(u: &mut Universe, t: TypeId) -> bool {
    u.any_part_mut(t, &mut |u, part| match *u.ty(part) {
        Type::Skolem(_, info) => without_repeated_parts(u, info) != info,
        _ => false,
    })
}

/// Drops the repeated parts of union `t`.
pub fn without_repeated_parts(u: &mut Universe, t: TypeId) -> TypeId {
    let Type::Or(a, b, soft) = *u.ty(t) else { return t };
    match (without_repeated_parts(u, a), without_repeated_parts(u, b)) {
        (x, y) if x == y => x,
        (x, y) => u.intern_type(Type::Or(x, y, soft)),
    }
}
