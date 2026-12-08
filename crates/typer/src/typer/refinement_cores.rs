// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Desugar.scala
//! The class parents of a refinement class (dotty's `stripToCore` in `refinedTypeToClass`).

use tasty::{Kind, SymbolId, Type, TypeId, Universe};

/// Lists the class parents of the refinement class of a refined type tree with parent type `t`
/// (dotty's `stripToCore`): an applied type or a class type itself, the parts of an intersection
/// in turn, of another type the cores of its underlying type (a refined or annotated type's
/// parent, an abstract type's upper bound, an alias's right-hand side, a path's widened type),
/// else `Any`, as for `A | B`. `Box` and `Other` for `(Box & Other) { def a: A }`.
pub fn refinement_cores(u: &mut Universe, t: TypeId) -> Vec<TypeId> {
    let mut out = Vec::new();
    strip_to_core(u, t, tasty::MAX_STEPS, &mut out);
    out
}

fn strip_to_core(u: &mut Universe, t: TypeId, steps: u32, out: &mut Vec<TypeId>) {
    let Some(steps) = steps.checked_sub(1) else { return out.push(tasty::ANY) };
    let referenced = match *u.ty(t) {
        Type::Sym(_, s) => Some(s),
        Type::TypeRef(..) => u.resolve_ref(t),
        _ => None,
    };
    match *u.ty(t) {
        Type::Applied(..) => out.push(t),
        _ if referenced.is_some_and(|s| u.symbol(s).kind == Kind::Class) => out.push(t),
        Type::And(l, r) => {
            strip_to_core(u, l, steps, out);
            strip_to_core(u, r, steps, out);
        }
        Type::Refined(p, ..) | Type::Annotated(p, _) | Type::Rec(_, p) | Type::Flexible(p) => {
            strip_to_core(u, p, steps, out)
        }
        _ => match underlying(u, t, referenced) {
            Some(next) => strip_to_core(u, next, steps, out),
            None => out.push(tasty::ANY),
        },
    }
}

/// The underlying type of type reference or path `t` to `referenced`: an alias's right-hand
/// side, an abstract type's upper bound seen from its prefix, a path's widened type.
fn underlying(u: &mut Universe, t: TypeId, referenced: Option<SymbolId>) -> Option<TypeId> {
    let Some(s) = referenced.filter(|&s| matches!(u.symbol(s).kind, Kind::Type | Kind::TypeParam)) else {
        return u.widen_once(t);
    };
    let dealiased = u.dealias(t);
    if dealiased != t {
        return Some(dealiased);
    }
    let info = match *u.ty(t) {
        Type::Sym(Some(p), _) | Type::TypeRef(p, _) => u.member_info(p, s),
        _ => u.info(s),
    };
    u.bounds(info).map(|(_, hi)| hi)
}
