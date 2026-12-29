// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Whether one implicit candidate is as good as another by their types (dotty's `isAsGood` and
//! `isAsGoodValueType` with `preferGeneral`).

use super::super::Typer;
use super::super::gadt_cast::unannotated;
use super::super::overloads::ArgMatch;
use super::super::type_ops::TypeOps;
use super::alt_types::prepared;
use super::candidates::Candidate;
use super::flipped::flipped;
use super::ranking::Scheme;
use crate::ctx::Ctx;
use tasty::{Type, TypeId};

/// Whether `a` of type `t1` is as good as `b` of type `t2` in `ctx` under `scheme`, the
/// constraint unchanged; `None` if undecided.
pub fn is_as_good(
    t: &mut Typer<'_>,
    a: (Candidate, TypeId),
    b: (Candidate, TypeId),
    (scheme, ctx): (Scheme, Ctx),
) -> Option<bool> {
    t.unconstrained(|t| as_good_in(t, a, b, (scheme, ctx)))
}

fn as_good_in(
    t: &mut Typer<'_>,
    (a, t1): (Candidate, TypeId),
    (b, t2): (Candidate, TypeId),
    (scheme, ctx): (Scheme, Ctx),
) -> Option<bool> {
    match *t.u.ty(t1) {
        Type::Method { params, .. } => {
            let mut args: Vec<TypeId> = t.u.params_of(params).iter().map(|&(_, p)| p).collect();
            let lambda = matches!(t.u.ty(t2), Type::Method { .. } | Type::Poly { .. } | Type::Lambda { .. });
            if args.is_empty() && lambda {
                return Some(true);
            }
            if t.u.symbol(a.sym).is_extension() && !t.u.symbol(b.sym).is_extension() {
                return Some(false);
            }
            if let Some(elem) = args.last().copied().and_then(|p| t.repeated_elem(p)) {
                if !takes_varargs(t, t2) {
                    return Some(false);
                }
                args.pop();
                args.push(elem);
            }
            let full_b = t.types().ref_type(b.prefix, b.sym);
            let full_b = t.method_info(full_b).unwrap_or(full_b);
            let full_b = t.poly_instance(full_b, b.sym, false);
            if t.u.method(full_b).is_none() {
                return Some(false);
            }
            t.applicable(b.sym, b.prefix, &args, false, ArgMatch::Compatible, ctx)
        }
        Type::Poly { .. } => {
            let t1 = t.poly_instance(t1, a.sym, true);
            as_good_in(t, (a, t1), (b, t2), (scheme, ctx))
        }
        _ => match *t.u.ty(t2) {
            Type::Method { .. } => Some(true),
            Type::Poly { result, .. } if t.u.method(result).is_some() => Some(true),
            Type::Poly { .. } => {
                let t2 = t.poly_instance(t2, b.sym, false);
                as_good_value(t, t1, t2, (a, scheme))
            }
            _ => as_good_value(t, t1, t2, (a, scheme)),
        },
    }
}

/// Tells whether the last parameter of the first clause of method type `tpe` is repeated.
fn takes_varargs(t: &mut Typer<'_>, tpe: TypeId) -> bool {
    let tpe = t.u.strip_poly(tpe);
    let last = t.u.method(tpe).and_then(|m| m.params.last().map(|&(_, p)| p));
    last.is_some_and(|p| t.repeated_elem(p).is_some())
}

/// dotty's `isAsGoodValueType`: under the intermediate scheme or for an old-style implicit `a`
/// by subtyping with contravariant arguments flipped, else by the other way round.
fn as_good_value(
    t: &mut Typer<'_>,
    t1: TypeId,
    t2: TypeId,
    (a, scheme): (Candidate, Scheme),
) -> Option<bool> {
    let mut ty = t.types();
    let (p1, p2) = (prepared(&mut ty, t1), prepared(&mut ty, t2));
    if scheme == Scheme::New && !ty.u.symbol(a.sym).is_old_implicit() {
        return Some(relaxed_conforms(&mut ty, p2, p1));
    }
    let (f1, f2) = (flipped(t, p1, 1)?, flipped(t, p2, 1)?);
    Some(relaxed_conforms(&mut t.types(), f1, f2))
}

/// `a <: b`, or numeric widening between value classes (dotty's `relaxed_<:<`).
pub fn relaxed_conforms(ty: &mut TypeOps<'_>, a: TypeId, b: TypeId) -> bool {
    ty.conforms(a, b) || widens(ty, a, b)
}

/// Tells whether `a` may conform to `b`, or widens to it, for some choice of type parameters and
/// type variables (`may_be_subtype_in`; dotty's `relaxed_<:<` under `Mode.TypevarsMissContext`).
pub fn may_conform(ty: &mut TypeOps<'_>, a: TypeId, b: TypeId) -> bool {
    ty.u.may_be_subtype_in(a, b, ty.constraint) || widens(ty, a, b)
}

/// Tells whether `a` widens to the value class `b` refers to, also annotated, as the parameter of
/// `implicit inline def f(inline x: Long): R` is.
fn widens(ty: &mut TypeOps<'_>, a: TypeId, b: TypeId) -> bool {
    let b = unannotated(ty.u, b);
    ty.referenced(b).is_some() && ty.widens_to(a, b)
}
