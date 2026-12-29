// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Whether an alternative applies to named arguments, reordered by its parameter names (dotty's
//! `ApplicableToTypes` with `reorder`).

use super::Member;
use super::applicability::{ArgMatch, applicable, applicable_slots, rigid_param_types};
use crate::ctx::Ctx;
use crate::typer::Typer;
use syntax::ast::NodeId;
use tasty::{SymbolId, Type, TypeId};

/// Checks whether `alt`, seen from `prefix`, applies to the arguments of `proto` of types
/// `arg_types`, named ones at the parameters of their names, as `f(y = 1, x = "a")` to
/// `def f(x: String, y: Int)`, the arguments past the parameters to a repeated one, as `arg_match`
/// asks; `Some(false)` if the names do not fit, `None` if undecided. Warns of the arguments named
/// by a deprecated name of `alt`'s parameters, also if `alt` is not chosen, as dotty does.
pub fn applicable_to_proto(
    t: &mut Typer,
    alt: SymbolId,
    prefix: Option<TypeId>,
    (proto, arg_types): (usize, &[TypeId]),
    views: bool,
    arg_match: ArgMatch,
    ctx: Ctx,
) -> Option<bool> {
    let args = t.protos[proto].args.clone();
    if args.iter().all(|&a| t.arg_name(a).is_none()) {
        return applicable(t, alt, prefix, arg_types, views, arg_match, ctx);
    }

    let tpe = t.u.intern_type(Type::Sym(prefix, alt));
    let info = t.method_info(tpe)?;
    let info = t.u.strip_poly(info);
    let Some(params) = t.u.method(info).map(|m| m.params.to_vec()) else { return Some(false) };
    let repeated = params.last().is_some_and(|&(_, p)| t.repeated_param_elem(p).is_some());
    let names: Vec<_> = params.into_iter().map(|(n, _)| n).collect();
    let names = t.param_names(Some(alt), &names, &args);
    let Ok(aligned) = t.ordered_args(&args, &names, repeated) else { return Some(false) };
    t.check_deprecated_arg_names(&args, Some(&aligned), &names);
    let slots: Vec<Option<TypeId>> = aligned
        .iter()
        .map(|slot| slot.and_then(|a| args.iter().position(|&b| b == a)).map(|i| arg_types[i]))
        .collect();
    applicable_slots(t, alt, prefix, &slots, views, arg_match, ctx)
}

/// Finds the parameter type of the first clause of `alt`, seen from `prefix`, that argument `i` of
/// `args` is passed for, the type parameters of `alt` rigid: that of its name for a named argument,
/// the element type of a repeated parameter for the arguments it takes.
pub fn formal_of_arg(
    t: &mut Typer,
    (alt, prefix): (SymbolId, TypeId),
    args: &[NodeId],
    i: usize,
) -> Option<TypeId> {
    let (formals, repeated) = rigid_param_types(t, alt, Some(prefix))?;
    if t.arg_name(args[i]).is_none() {
        return formals.get(i).or(formals.last().filter(|_| repeated)).copied();
    }
    formals.get(position_of_arg(t, (alt, Some(prefix)), args, i)?).copied()
}

/// Finds the position of the parameter of the first clause of `alt`, seen from `prefix`, that
/// argument `i` of `args` is passed for: that of its name for a named argument, else `i`.
pub fn position_of_arg(t: &mut Typer, (alt, prefix): Member, args: &[NodeId], i: usize) -> Option<usize> {
    let Some(name) = t.arg_name(args[i]) else { return Some(i) };
    let tpe = t.u.intern_type(Type::Sym(prefix, alt));
    let info = t.method_info(tpe)?;
    let info = t.u.strip_poly(info);
    let names: Vec<_> = t.u.method(info)?.params.iter().map(|&(n, _)| n).collect();
    let names = t.param_names(Some(alt), &names, args);
    names.names.iter().position(|p| names.is_matched_by(p, &name))
}
