// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Types without skolems.

use tasty::approx::{self, Approx};
use tasty::{Kind, NOTHING, Type, TypeId, Universe};

/// Approximates `t` by a type without skolems: a skolem by its type where it occurs covariantly,
/// by `Nothing & ` its type contravariantly, by a wildcard up to its type as an invariant type
/// argument, an alias member selected on it by its right-hand side, another by its bounds where the
/// place is not covariant (dotty's `deskolemized`, and the `reduceProjection` of the `simplify`
/// that follows it).
pub fn deskolemized(u: &mut Universe, t: TypeId) -> TypeId {
    if has_skolem(u, t) { deskolemized_at(u, t, 1).hi() } else { t }
}

fn deskolemized_at(u: &mut Universe, t: TypeId, v: i8) -> Approx {
    if let Some(alias) = alias_on_skolem(u, t) {
        return deskolemized_at(u, alias, v);
    }
    match *u.ty(t) {
        Type::Skolem(_, info) => {
            let hi = deskolemized_at(u, info, 1);
            approx::range(u, Approx::Exact(NOTHING), hi, v)
        }
        _ => approx::map_over(u, t, v, &mut deskolemized_at),
    }
}

/// Determines the right-hand side of the type alias member `t` selects on a skolem, if it does.
fn alias_on_skolem(u: &mut Universe, t: TypeId) -> Option<TypeId> {
    let (Type::Sym(Some(p), _) | Type::TypeRef(p, _)) = *u.ty(t) else { return None };
    let Type::Skolem(_, info) = *u.ty(p) else { return None };
    let s = match *u.ty(t) {
        Type::Sym(_, s) => s,
        Type::TypeRef(_, name) => u.resolve(p, name, true)?,
        _ => return None,
    };
    if u.symbol(s).kind != Kind::Type {
        return None;
    }
    let info = deskolemized(u, info);
    let member = u.refinement_info(info, s).unwrap_or_else(|| u.member_info(info, s));
    u.type_alias(member)
}

/// Replaces the alias members `t` selects on skolems by their right-hand sides, as `Spec[Int]` for
/// `Out` of a value of type `Test { type Out = Spec[Int] }`; `None` if a skolem remains.
pub fn aliases_on_skolems_replaced(u: &mut Universe, t: TypeId) -> Option<TypeId> {
    let replaced = u.map_type(t, &mut |u, x| {
        let alias = alias_on_skolem(u, x)?;
        Some(aliases_on_skolems_replaced(u, alias).unwrap_or(alias))
    });
    (!has_skolem(u, replaced)).then_some(replaced)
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

/// Whether `t` has a skolem in it, also in an annotation's arguments.
pub fn has_skolem(u: &Universe, t: TypeId) -> bool {
    u.any_mapped_part(t, &mut |u, part| matches!(u.ty(part), Type::Skolem(..)))
}
