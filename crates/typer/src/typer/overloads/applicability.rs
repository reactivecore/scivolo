// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Whether an alternative applies to arguments of given types (dotty's `isApplicableMethodRef`),
//! and the parameter types it is compared by.

use super::compatible::{compatible, sam_takes, wildcard_arg_ok};
use super::normalized::normalized;
use super::poly_instances::poly_instance;
use crate::ctx::Ctx;
use crate::typer::dependent_params::{applied_result, clause_param};
use crate::typer::{Pt, Typer};
use syntax::config::Features;
use tasty::{SymbolId, Type, TypeId, Universe};

/// How an argument has to fit its parameter (dotty's `ArgMatch`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArgMatch {
    /// Its type is compatible with the parameter's, as when one alternative is compared with
    /// another or a member is matched against a call.
    Compatible,
    /// Its type is compatible, or is so once its wildcards are captured, as when the
    /// alternatives that apply to a call are found.
    CompatibleCap,
    /// As `CompatibleCap`, or it is a function's and the parameter a `PartialFunction`, as when
    /// the members a call could still apply to are found before it is tried.
    Callable,
}

/// Checks whether arguments of types `args`, their wildcards within the parameter's or, by
/// `arg_match`, captured, fit the first parameter clause of `alt` seen from `prefix` in `ctx`,
/// through implicit conversions if `views`: `None` if undecided.
pub fn applicable(
    t: &mut Typer,
    alt: SymbolId,
    prefix: Option<TypeId>,
    args: &[TypeId],
    views: bool,
    arg_match: ArgMatch,
    ctx: Ctx,
) -> Option<bool> {
    let slots: Vec<Option<TypeId>> = args.iter().copied().map(Some).collect();
    applicable_slots(t, alt, prefix, &slots, views, arg_match, ctx)
}

/// Checks `applicable` for arguments aligned with the parameters, `None` where a parameter gets
/// none and takes its default or an empty vararg, as `f(y = 1)` of `def f(x: Int = 0, y: Int)`;
/// the constraint unchanged.
pub fn applicable_slots(
    t: &mut Typer,
    alt: SymbolId,
    prefix: Option<TypeId>,
    args: &[Option<TypeId>],
    views: bool,
    arg_match: ArgMatch,
    ctx: Ctx,
) -> Option<bool> {
    t.unconstrained(|t| applicable_with_vars(t, alt, prefix, args, views, arg_match, ctx))
}

/// Checks `applicable_slots`, constraining type variables.
pub fn applicable_with_vars(
    t: &mut Typer,
    alt: SymbolId,
    prefix: Option<TypeId>,
    args: &[Option<TypeId>],
    views: bool,
    arg_match: ArgMatch,
    ctx: Ctx,
) -> Option<bool> {
    let info = applied_info(t, alt, prefix, true)?;
    let (mut params, repeated) = first_clause(t, info)?;
    let method = t.u.method(info)?;
    let binder = method.binder;
    let names: Vec<_> = method.params.iter().map(|&(name, _)| name).collect();
    let elem = repeated.then(|| params.pop()).flatten();
    if args.len() > params.len() && elem.is_none() {
        return Some(false);
    }
    let missing = (0..params.len()).filter(|&i| args.get(i).is_none_or(Option::is_none)).collect::<Vec<_>>();
    if !missing.is_empty() {
        let defaults = t.default_params(alt);
        if !missing.iter().all(|&i| defaults.get(i) == Some(&true)) {
            return Some(false);
        }
    }

    let original = t.mapped_alts.get(&alt).map_or(alt, |&(o, _)| o);
    let mut all = true;
    let mut before = Vec::new();
    for (i, &a) in args.iter().enumerate() {
        let p = params.get(i).copied().or(elem)?;
        let dependent = i > 0
            && t.u.any_part(p, &mut |u, x| clause_param(u, x, (binder, &names), Some(original)).is_some());
        let p = match dependent {
            true => applied_result(t.u, p, (binder, &names), Some(original), &before),
            false => p,
        };
        if i < params.len() {
            before.push(a.unwrap_or(p));
        }
        let Some(a) = a else { continue };
        if let Some(e) = t.repeated_elem(a) {
            let placed = i == params.len() && i + 1 == args.len()
                || i >= params.len()
                    && t.feature_enabled(Features::MULTI_SPREADS, "experimental.multiSpreads", ctx);
            let p = t.from_java_object(Some(alt), p);
            all &= placed && elem.is_some() && t.conforms(e, p);
            continue;
        }
        let p = t.from_java_object(Some(alt), p);
        let a = method_value_type(t, a, p)?;
        let (a, p) = (by_name_result(t.u, a), by_name_result(t.u, p));
        let fits = compatible(t, a, p, views, ctx)? || wildcard_arg_ok(t, a, p);
        let fits = fits || arg_match == ArgMatch::Callable && sam_takes(t, a, p).ok()? == Some(true);
        let capture = arg_match != ArgMatch::Compatible;
        all &= fits || capture && t.captured_args(a).is_some_and(|c| t.conforms(c, p));
    }
    Some(all)
}

/// Normalizes type `arg` of an argument that is a method not applied yet for parameter type `param`,
/// as `ident` of a `def ident[T](t: T): T` to `T => T` with a type variable `T`; other types stay;
/// `None` if that is not supported (dotty's `argType` of a tree).
fn method_value_type(t: &mut Typer, arg: TypeId, param: TypeId) -> Option<TypeId> {
    let Some(method) = t.u.sym_of(arg) else { return Some(arg) };
    match t.method_info(arg) {
        Some(info) if matches!(t.u.ty(info), Type::Method { .. } | Type::Poly { .. }) => {
            normalized(t, info, method, Pt::Type(param)).ok()
        }
        _ => Some(arg),
    }
}

/// Gives the result type of by-name type `x`, else `x`.
fn by_name_result(u: &Universe, x: TypeId) -> TypeId {
    u.by_name(x).unwrap_or(x)
}

/// Finds `param_types` of `alt` with its type parameters, if any, replaced by fresh abstract
/// types within their bounds (dotty's `newTypeParams` in `isAsGood`).
pub fn rigid_param_types(
    t: &mut Typer,
    alt: SymbolId,
    prefix: Option<TypeId>,
) -> Option<(Vec<TypeId>, bool)> {
    let tpe = t.u.intern_type(Type::Sym(prefix, alt));
    let info = t.method_info(tpe)?;
    if t.u.poly(info).is_none() {
        return param_types(t, alt, prefix, false);
    }
    let info = poly_instance(t, info, alt, true);
    first_clause(t, info)
}

/// Finds the parameter types of the first clause of `alt` seen from `prefix`, a repeated one as
/// its element type, and whether the last is repeated; of a polymorphic `alt` only if `poly`,
/// its type parameters replaced by fresh type variables within their bounds.
pub fn param_types(
    t: &mut Typer,
    alt: SymbolId,
    prefix: Option<TypeId>,
    poly: bool,
) -> Option<(Vec<TypeId>, bool)> {
    let info = applied_info(t, alt, prefix, poly)?;
    first_clause(t, info)
}

/// Finds the type of `alt` seen from `prefix`; of a polymorphic `alt` only if `poly`, its type
/// parameters replaced by fresh type variables within their bounds.
fn applied_info(t: &mut Typer, alt: SymbolId, prefix: Option<TypeId>, poly: bool) -> Option<TypeId> {
    let tpe = t.u.intern_type(Type::Sym(prefix, alt));
    let info = t.method_info(tpe)?;
    match t.u.poly(info).is_some() {
        true if !poly => None,
        true => Some(poly_instance(t, info, alt, false)),
        false => Some(info),
    }
}

/// Finds the parameter types of method type `info`, a repeated last one as its element type,
/// and whether it is repeated.
fn first_clause(t: &mut Typer, info: TypeId) -> Option<(Vec<TypeId>, bool)> {
    let mut types = t.u.method(info)?.param_types();
    let elem = types.last().and_then(|&p| t.repeated_param_elem(p));
    if let Some(e) = elem {
        *types.last_mut().expect("a parameter") = e;
    }
    Some((types, elem.is_some()))
}
