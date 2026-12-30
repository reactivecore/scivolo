// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Types compared by the intermediate scheme with contravariant arguments made covariant (dotty's
//! `flip` in `isAsGoodValueType`).

use super::super::Typer;
use tasty::{Kind, SymbolId, Type, TypeId};

/// Replaces each argument of a contravariant parameter in a covariant position of `tpe`, at variance
/// `v`, by a function from it to `Unit` (dotty's `flip`); `None` where the variance of a type
/// constructor's parameters is unknown.
pub fn flipped(t: &mut Typer<'_>, tpe: TypeId, v: i8) -> Option<TypeId> {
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
