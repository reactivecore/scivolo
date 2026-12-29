// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Whether one implicit candidate is as good as another by their types (dotty's `isAsGood` and
//! `isAsGoodValueType` with `preferGeneral`).

use super::super::Typer;
use super::super::overloads::ArgMatch;
use super::super::type_ops::TypeOps;
use super::alt_types::prepared;
use super::candidates::Candidate;
use super::ranking::Scheme;
use crate::ctx::Ctx;
use tasty::{Kind, SymbolId, Type, TypeId};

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

/// Tells whether `a` widens to the value class `b` refers to.
fn widens(ty: &mut TypeOps<'_>, a: TypeId, b: TypeId) -> bool {
    ty.referenced(b).is_some() && ty.widens_to(a, b)
}

/// `tpe` at variance `v` with each argument of a contravariant parameter in a covariant
/// position replaced by a function from it to `Unit` (dotty's `flip`); `None` where the
/// variance of a type constructor's parameters is unknown.
fn flipped(t: &mut Typer<'_>, tpe: TypeId, v: i8) -> Option<TypeId> {
    if v == 0 {
        return Some(tpe);
    }
    match *t.u.ty(tpe) {
        Type::Applied(tycon, args) => {
            let class = match *t.u.ty(tycon) {
                Type::Sym(_, s) => Some(s),
                Type::TypeRef(p, n) => t.u.resolve(p, n, true),
                _ => None,
            };
            let Some(class) = class else {
                let open = matches!(t.u.ty(tycon), Type::Var(_) | Type::Param(..));
                return open.then_some(tpe);
            };
            let Some(signs) = param_variances(t, tycon, class, t.u.types_of(args).len()) else {
                return (t.u.symbol(class).kind == Kind::TypeParam).then_some(tpe);
            };
            let mut out = Vec::new();
            for (i, pv) in signs.into_iter().enumerate() {
                let arg = t.u.types_of(args)[i];
                out.push(flipped_arg(t, arg, pv, v)?);
            }
            Some(t.u.intern_applied(tycon, &out))
        }
        Type::And(x, y) => {
            let (x, y) = (flipped(t, x, v)?, flipped(t, y, v)?);
            Some(t.u.intern_type(Type::And(x, y)))
        }
        Type::Or(x, y, soft) => {
            let (x, y) = (flipped(t, x, v)?, flipped(t, y, v)?);
            Some(t.u.intern_type(Type::Or(x, y, soft)))
        }
        Type::Annotated(x, _) => {
            let x = flipped(t, x, v)?;
            Some(t.u.derived_annotated(tpe, x))
        }
        Type::Flexible(x) => {
            let x = flipped(t, x, v)?;
            Some(t.u.flexible(x))
        }
        Type::Refined(parent, name, info) => {
            let (parent, info) = (flipped(t, parent, v)?, flipped(t, info, v)?);
            Some(t.u.intern_type(Type::Refined(parent, name, info)))
        }
        Type::Alias(_) => Some(tpe),
        Type::Bounds(lo, hi) => {
            let (lo, hi) = (flipped(t, lo, -v)?, flipped(t, hi, v)?);
            Some(t.u.intern_type(Type::Bounds(lo, hi)))
        }
        Type::Lambda { .. } => flipped_lambda(t, tpe, v),
        _ => {
            let applied = t.u.any_part(tpe, &mut |u, part| matches!(u.ty(part), Type::Applied(..)));
            (!applied).then_some(tpe)
        }
    }
}

/// Flips the result of type lambda `tpe` at variance `v` and the bounds of its parameters at the
/// opposite one (`flipped`).
fn flipped_lambda(t: &mut Typer<'_>, tpe: TypeId, v: i8) -> Option<TypeId> {
    let Type::Lambda { binder, params, result } = *t.u.ty(tpe) else { return Some(tpe) };
    let mut mapped = t.u.params_of(params).to_vec();
    for (_, bounds) in &mut mapped {
        *bounds = flipped(t, *bounds, -v)?;
    }
    let result = flipped(t, result, v)?;
    Some(t.u.intern_lambda(binder, &mapped, result))
}

/// Flips argument `arg` of a parameter of variance `pv` in an application at variance `v`
/// (`flipped`).
fn flipped_arg(t: &mut Typer<'_>, arg: TypeId, pv: i8, v: i8) -> Option<TypeId> {
    if v <= 0 || pv >= 0 {
        let av = t.u.arg_variance(arg, pv, v);
        return flipped(t, arg, av);
    }
    let av = t.u.arg_variance(arg, -1, -1);
    let arg = flipped(t, arg, av)?;
    let unit = crate::defn::type_ref(t.u, t.defn.unit);
    let function = t.function_class(1)?;
    Some(t.u.intern_applied(function, &[arg, unit]))
}

/// The variance signs of the `n` type parameters of `tycon`, which names `class`: those of the
/// type lambda it is an alias of, structural without variance annotations, else its declared
/// ones; `None` if unknown (dotty's `tycon.typeParams` with `paramVarianceSign`).
fn param_variances(t: &mut Typer<'_>, tycon: TypeId, class: SymbolId, n: usize) -> Option<Vec<i8>> {
    t.complete(class);
    let alias = t.u.referenced_alias(tycon);
    if alias.and_then(|a| t.u.lambda(a)).is_some_and(|l| l.params.len() == n) {
        return Some(t.u.tycon_variances(tycon, n));
    }
    let params = t.u.type_params(class);
    (params.len() == n).then(|| params.iter().map(|&p| t.u.symbol(p).variance() as i8).collect())
}
