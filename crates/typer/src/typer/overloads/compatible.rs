// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Whether an argument fits a parameter (dotty's `isCompatible`): by subtyping and numeric
//! widening, closures by their single abstract method, and with implicit conversions.

use crate::ctx::{Ctx, Mode};
use crate::tpd::Tree as T;
use crate::typer::implicits::Goal;
use crate::typer::{Refusal, Typer, state::TyperMark};
use tasty::{MAX_IMPLEMENTED_ARITY, TypeId};

/// Checks whether an argument of type `arg` fits a parameter of type `param` in `ctx`, through
/// an implicit conversion if `views` and `ctx` has them (dotty's `isCompatible`, else its direct
/// applicability): `None` if undecided.
pub fn compatible(t: &mut Typer, arg: TypeId, param: TypeId, views: bool, ctx: Ctx) -> Option<bool> {
    if t.conforms(arg, param) {
        return Some(true);
    }
    let views = views && !ctx.mode.is(Mode::NO_VIEWS);
    match sam_arg_ok(t, arg, param, views) {
        Ok(Some(fits)) => return Some(fits),
        Ok(None) => {}
        Err(_) => return None,
    }
    is_compatible(t, arg, param, views, ctx)
}

/// Checks whether a value of type `arg` conforms or widens to `param` as a number, or converts to
/// it if `views` (dotty's `isCompatible`): `None` if undecided.
pub fn is_compatible(t: &mut Typer, arg: TypeId, param: TypeId, views: bool, ctx: Ctx) -> Option<bool> {
    if relaxed_conforms(t, arg, param) {
        return Some(true);
    }
    if !views {
        return Some(false);
    }
    view_exists(t, arg, param, ctx)
}

/// Checks whether `a` conforms or widens to `b` as a number (dotty's `relaxed_<:<`).
fn relaxed_conforms(t: &mut Typer, a: TypeId, b: TypeId) -> bool {
    if t.conforms(a, b) {
        return true;
    }
    let (Some(a), Some(b)) = (t.value_class(a), t.value_class(b)) else { return false };
    crate::typer::widening::widens(&a, &b)
}

/// Checks whether an argument of type `arg` with a wildcard argument could fit `param`, the
/// same class applied: `Class[? <: Object]` fits `Class[T]` as `Object` conforms to `T`, each
/// wildcard's bounds within the parameter's argument and other arguments the same (dotty's
/// `wildcardArgOK`).
pub fn wildcard_arg_ok(t: &mut Typer, arg: TypeId, param: TypeId) -> bool {
    let arg = t.zonk(arg);
    let param = t.zonk(param);
    let Some((tycon_a, args_a)) = t.u.applied(arg).map(|(c, a)| (c, a.to_vec())) else { return false };
    if !args_a.iter().any(|&a| t.u.bounds(a).is_some()) {
        return false;
    }
    let Some((tycon_p, args_p)) = t.u.applied(param).map(|(c, a)| (c, a.to_vec())) else { return false };
    if args_a.len() != args_p.len() || !(t.conforms(tycon_a, tycon_p) && t.conforms(tycon_p, tycon_a)) {
        return false;
    }

    args_a.into_iter().zip(args_p).all(|(a, p)| match (t.u.bounds(a), t.u.bounds(p)) {
        (Some((lo, hi)), Some((plo, phi))) => relaxed_conforms(t, plo, lo) && relaxed_conforms(t, hi, phi),
        (Some((_, hi)), None) => relaxed_conforms(t, hi, p),
        (None, Some((plo, phi))) => relaxed_conforms(t, plo, a) && relaxed_conforms(t, a, phi),
        (None, None) => t.conforms(a, p) && t.conforms(p, a),
    })
}

/// Checks whether an implicit conversion takes a value of type `arg` to `param`, or `arg` is a
/// named tuple whose values conform to `param`, a `Tuple`, never in code typed after the typer (a
/// `typeChecks` in an inline method) or a macro's `Select.overloaded`, as dotty's `viewExists`:
/// `None` if the search is outside the subset.
pub fn view_exists(t: &mut Typer, arg: TypeId, param: TypeId, ctx: Ctx) -> Option<bool> {
    if ctx.after_typer || ctx.mode.is(Mode::NO_VIEWS) {
        return Some(false);
    }
    let tuple = t.resolve_full_name(crate::defn::TUPLE, true);
    if let (Some(values), Some(tuple)) = (t.stripped_named_tuple(arg), tuple)
        && t.u.base_type(param, tuple).is_some()
        && t.conforms(values, param)
    {
        return Some(true);
    }

    let before = TyperMark::trial(t);
    let dummy = t.tpd.node(T::TypeTree { inferred: true }, syntax::ast::Span::NONE, Some(arg), None);
    let found = t.converted(dummy, Goal::Conform(param), ctx);
    let clean = !before.reports.failed(t);
    before.abandon(t);
    match found {
        Ok(found) if clean => Some(found.is_some()),
        _ => None,
    }
}

/// Checks `sam_takes`; `None` too if `param` is a `PartialFunction` unless `views` (dotty's
/// `argOK`, whose `SAMargOK` takes a `PartialFunction` only with `ImplicitsEnabled`).
fn sam_arg_ok(t: &mut Typer, arg: TypeId, param: TypeId, views: bool) -> Result<Option<bool>, Refusal> {
    if !views && t.is_partial_function(param) {
        return Ok(None);
    }
    sam_takes(t, arg, param)
}

/// Checks whether an argument of function type `arg` fits single abstract method type `param`,
/// also a `PartialFunction`: `arg` conforms to the function type of the method (dotty's
/// `SAMargOK`); `None` if `arg` is no function type or `param` no such type.
pub fn sam_takes(t: &mut Typer, arg: TypeId, param: TypeId) -> Result<Option<bool>, Refusal> {
    let arg = t.u.widen(arg);
    let Some(n) = (0..=MAX_IMPLEMENTED_ARITY).find(|&n| t.function_parts(arg, n).is_some()) else {
        return Ok(None);
    };
    if t.function_parts(param, n).is_some() {
        return Ok(None);
    }
    let Some(sam) = t.sam_shape(param, n)? else { return Ok(None) };
    let class = t.function_class(n).ok_or(Refusal::gap("function class"))?;
    let mut args = sam.params;
    args.push(sam.result);
    let fun = t.u.intern_applied(class, &args);
    Ok(Some(t.conforms(arg, fun)))
}
