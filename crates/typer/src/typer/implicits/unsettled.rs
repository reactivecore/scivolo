// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Expected types of implicit searches with type variables: what a search looks for in their
//! place, ones too unspecific to search; variables settled by their bounds.

use super::super::type_ops::TypeOps;
use tasty::{Type, TypeId, TypeVars, Universe};

/// What the search looks for in place of `tpe` (dotty's `wildApprox`): the upper bound of an
/// uninstantiated type variable bounded from above only; that bound applied to the arguments
/// of such a variable applied, if it is a class taking as many; an intersection with such
/// sides with each side so.
pub fn var_upper_bound(ty: &mut TypeOps<'_>, tpe: TypeId) -> Option<TypeId> {
    let tpe = ty.zonk(tpe);
    let (var, args) = match *ty.u.ty(tpe) {
        Type::Var(v) => (v, None),
        Type::Applied(c, args) => (ty.u.var(c)?, Some(args)),
        Type::And(a, b) => {
            let (x, y) = (var_upper_bound(ty, a), var_upper_bound(ty, b));
            if x.is_none() && y.is_none() {
                return None;
            }
            return Some(ty.u.intern_type(Type::And(x.unwrap_or(a), y.unwrap_or(b))));
        }
        _ => return None,
    };
    let (lo, hi) = ty.constraint.bounds(var);
    if lo != tasty::NOTHING || ty.is_exactly_any(hi) {
        return None;
    }
    let hi = ty.zonk(hi);
    let Some(args) = args else { return Some(hi) };
    let class = ty.u.class_symbol(hi).filter(|_| ty.u.sym_of(hi).is_some())?;
    (ty.u.type_params(class).len() == ty.u.types_of(args).len())
        .then(|| ty.u.intern_type(Type::Applied(hi, args)))
}

/// `tpe` with its type variables whose bounds hold one type only instantiated to it, or
/// to their upper bound if their lower bound is not normal and both normalize alike, dealiased
/// with their annotations kept, and so those of the instances (dotty's `replaceSingletons`).
pub fn determined(ty: &mut TypeOps<'_>, tpe: TypeId) -> TypeId {
    let mut tpe = ty.zonk(tpe);
    for _ in 0..4 {
        let mut changed = false;
        for v in ty.open_vars(tpe) {
            let (lo, hi) = ty.constraint.bounds(v);
            let normal = ty.u.normalized(lo);
            if normal != lo && normal == ty.u.normalized(hi) {
                let inst = ty.u.replacement(hi);
                ty.constraint.instantiate(v, inst);
                changed = true;
            } else if lo == hi
                || dealiased_parts(ty, lo) == dealiased_parts(ty, hi)
                || is_singleton(ty, lo, hi)
            {
                let inst = ty.u.replacement(lo);
                ty.constraint.instantiate(v, inst);
                changed = true;
            }
        }
        tpe = ty.zonk(tpe);
        if !changed {
            break;
        }
    }
    tpe
}

/// Tells whether bounds `lo` and `hi`, neither of them a type variable, hold one type only (dotty's
/// `hi frozen_<:< lo` in `replaceSingletons`); not for the conflicting bounds of `t` in
/// `case _: Foo[t]` with `trait Foo[X >: Any <: Nothing]`, which is no type variable in dotty.
fn is_singleton(ty: &mut TypeOps<'_>, lo: TypeId, hi: TypeId) -> bool {
    let bounded = lo != tasty::NOTHING && hi != tasty::ANY && ty.u.var(lo).or(ty.u.var(hi)).is_none();
    bounded
        && ty.u.is_subtype_frozen_in(hi, lo, ty.constraint)
        && ty.u.is_subtype_frozen_in(lo, hi, ty.constraint)
}

/// `tpe` zonked with the aliases among its parts dealiased, also those of an alias's right-hand
/// side.
fn dealiased_parts(ty: &mut TypeOps<'_>, tpe: TypeId) -> TypeId {
    let tpe = ty.zonk(tpe);
    deep_dealiased(ty.u, tpe)
}

/// `t` with the aliases among its parts dealiased, also those of an alias's right-hand side; match
/// aliases kept.
fn deep_dealiased(u: &mut Universe, t: TypeId) -> TypeId {
    u.map_type(t, &mut |u, x| {
        let d = u.dealias_keep_match(x);
        (d != x).then(|| deep_dealiased(u, d))
    })
}

/// Whether `tpe` is `Any`, `AnyRef`, or an uninstantiated type variable bounded by them, which
/// no search may answer (dotty's `isUnderspecified`).
pub fn is_underspecified(ty: &mut TypeOps<'_>, tpe: TypeId) -> bool {
    let tpe = ty.zonk(tpe);
    let node = *ty.u.ty(tpe);
    match node {
        Type::Var(v) => {
            let (_, hi) = ty.constraint.bounds(v);
            is_underspecified(ty, hi)
        }
        Type::Or(a, b, _) if ty.u.class_symbol(b) == Some(ty.u.defn().null) => is_underspecified(ty, a),
        Type::Sym(..) | Type::TypeRef(..) => {
            let b = ty.u.defn();
            let tpe = ty.u.dealias(tpe);
            let inner = *ty.u.ty(tpe);
            let class = match inner {
                Type::Sym(_, s) => Some(s),
                Type::TypeRef(p, n) => ty.u.resolve(p, n, true),
                _ => None,
            };
            class.is_some_and(|c| c == b.any || c == b.object)
        }
        _ => false,
    }
}
