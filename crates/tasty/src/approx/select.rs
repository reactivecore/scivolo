// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Selections on a prefix that an approximating map changed.

use super::{Approx, PartMap};
use crate::symbols::Kind;
use crate::{NOTHING, SymbolId, Type, TypeId, Universe};

/// Determines reference `t` with prefix `p` that mapped to `pre` (dotty's `derivedSelect` of
/// `ApproximatingTypeMap`): on a range, what the member of the upper prefix stands for if
/// known, as `String` for `type T = String`, else the range of the member on both prefixes:
/// `Outer[A]#In` at an invariant place of `Sub[?]` lies between `Nothing` and `Outer[?]#In`.
pub fn derived_select(
    u: &mut Universe,
    t: TypeId,
    p: TypeId,
    pre: Approx,
    v: i8,
    m: &mut PartMap<'_>,
) -> Approx {
    if pre == Approx::Exact(p) {
        return Approx::Exact(t);
    }
    let member = selected_member(u, t);
    let (lo, hi) = match pre {
        Approx::Exact(q) => return select_on(u, t, q, member, v),
        Approx::Range(lo, hi) => (lo, hi),
    };
    if let Some(s) = member
        && let Some(widened) = widened_member(u, hi, s, v, m)
    {
        return widened;
    }
    let lo = select_on(u, t, lo, member, v).lo();
    let hi = select_on(u, t, hi, member, v).hi();
    super::range(u, Approx::Exact(lo), Approx::Exact(hi), v)
}

/// Determines what argument `arg` stands for at variance `v`: the range of a wildcard's bounds,
/// else `arg`.
pub fn arg(u: &mut Universe, arg: TypeId, v: i8) -> Approx {
    match *u.ty(arg) {
        Type::Bounds(lo, hi) => super::range(u, Approx::Exact(lo), Approx::Exact(hi), v),
        _ => Approx::Exact(arg),
    }
}

fn selected_member(u: &mut Universe, t: TypeId) -> Option<SymbolId> {
    match *u.ty(t) {
        Type::Sym(_, s) => Some(s),
        _ => u.resolve_ref(t),
    }
}

/// `t` selected on `q` (dotty's `NamedType.derivedSelect`): `Nothing` on `Nothing`, the
/// argument `q` gives a class type parameter, the alias a refinement of `q` gives the name.
fn select_on(u: &mut Universe, t: TypeId, q: TypeId, member: Option<SymbolId>, v: i8) -> Approx {
    if q == NOTHING {
        return Approx::Exact(NOTHING);
    }
    let node = *u.ty(t);
    if let Some(s) = member {
        if let Some(a) = u.arg_for_param(q, s) {
            return arg(u, a, v);
        }
        let name = u.symbol(s).name.clone();
        if let Some(alias) = u.lookup_refined(q, &name) {
            return Approx::Exact(alias);
        }
    }
    let selected = match node {
        Type::Sym(_, s) => Type::Sym(Some(q), u.member_on_prefix(q, s)),
        Type::TypeRef(_, n) => Type::TypeRef(q, n),
        Type::TermRef(_, n) => Type::TermRef(q, n),
        other => other,
    };
    Approx::Exact(u.intern_type(selected))
}

/// What member `s` of `hi`, an upper prefix, stands for under every prefix below `hi` (dotty's
/// `expandParam`, `tryWiden`): the argument of a class type parameter, the alias or bounds of
/// a type member, the singleton type of a term member.
fn widened_member(u: &mut Universe, hi: TypeId, s: SymbolId, v: i8, m: &mut PartMap<'_>) -> Option<Approx> {
    match u.symbol(s).kind {
        Kind::TypeParam => {
            let arg = u.arg_for_param(hi, s)?;
            Some(info(u, arg, v, m))
        }
        Kind::Type => {
            let refined = u.refinement_info(hi, s);
            if refined.is_none() {
                let selected = u.intern_type(Type::Sym(Some(hi), s));
                if let Some(alias) = u.referenced_alias(selected) {
                    return Some(m(u, alias, v));
                }
            }
            let refined = refined.or_else(|| u.overriding_bounds(hi, s));
            let i = refined.unwrap_or_else(|| u.member_info(hi, s));
            let i = u.lambda_bounds(i);
            matches!(u.ty(i), Type::Alias(_) | Type::Bounds(..)).then(|| info(u, i, v, m))
        }
        k if k.is_term() => {
            let info = u.member_info(hi, s);
            let singleton = match *u.ty(info) {
                Type::TermRef(..) | Type::This(_) | Type::Constant(..) | Type::Str(_) => true,
                Type::Sym(_, x) => u.symbol(x).kind.is_term(),
                _ => false,
            };
            singleton.then(|| m(u, info, v))
        }
        _ => None,
    }
}

/// An alias as its type, bounds as their range, anything else as it is, mapped.
fn info(u: &mut Universe, info: TypeId, v: i8, m: &mut PartMap<'_>) -> Approx {
    match *u.ty(info) {
        Type::Alias(x) => m(u, x, v),
        Type::Bounds(lo, hi) => {
            let (lo, hi) = (m(u, lo, -v), m(u, hi, v));
            super::range(u, lo, hi, v)
        }
        _ => m(u, info, v),
    }
}
