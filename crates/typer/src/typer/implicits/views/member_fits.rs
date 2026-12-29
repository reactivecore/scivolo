// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Whether the member a conversion gives applies to the arguments of a call (dotty's
//! `FunProto.isMatchedBy` within `SelectionProto.isMatchedBy`).

use super::super::super::Typer;
use super::super::super::overloads::{ArgMatch, Member, applicable_slots};
use super::super::candidates::Candidate;
use super::called_members::called_members;
use super::{Goal, ViewProto};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree};
use names::nme;
use syntax::ast::Span;
use tasty::{SymbolId, Type, TypeId};

/// Tells whether `result`, a conversion's result before its implicit arguments and context function
/// applications, is a class type other than `Nothing`, refined or not, without the member `goal`
/// selects, so that the conversion is no candidate and its implicit arguments are not searched
/// (dotty's `SelectionProto.isMatchedBy` in `candidateKind`).
pub fn lacks_member(t: &mut Typer<'_>, result: TypeId, goal: Goal) -> bool {
    let Some(name) = goal.member() else { return false };
    let value = t.strip_implicit(result);
    let value = t.context_result(value);
    let value = t.zonk(value);
    let class_type = without_refinements(t, value);
    t.u.class_symbol(class_type).is_some()
        && !t.u.is_nothing_ref(class_type)
        && t.type_members(class_type, name).is_empty()
        && !refines_member(t, value, name)
}

/// Strips the refinements off `tpe`, as `Ops[F] { type T = F }` to `Ops[F]`.
fn without_refinements(t: &mut Typer<'_>, mut tpe: TypeId) -> TypeId {
    loop {
        tpe = t.u.dealias(tpe);
        match *t.u.ty(tpe) {
            Type::Refined(parent, ..) | Type::Rec(_, parent) => tpe = parent,
            _ => return tpe,
        }
    }
}

/// Tells whether a refinement of `tpe` gives a term member `name`, as `name` of
/// `AnyRef { def name: String }`.
pub fn refines_member(t: &mut Typer<'_>, tpe: TypeId, name: &str) -> bool {
    let name = t.u.intern_name(name);
    t.u.refinement_or_bound_named(tpe, name).is_some()
}

/// Tells whether a member `name` of `q` applies to the arguments of `proto` without converting
/// them, as within an implicit search.
pub fn member_applies(t: &mut Typer<'_>, q: TNodeId, name: &str, proto: &ViewProto, ctx: Ctx) -> bool {
    let tpe = t.tpd.tpe(q);
    let members = called_members(t, tpe, name);
    let (applies, _) =
        t.speculatively(|t| members.iter().any(|&m| applies_to(t, m, proto, ctx) != Some(false)));
    applies
}

/// Tells whether `s`, a member of `prefix`, applies to the arguments of `proto`, a named one at the
/// parameter it names, without converting them; `None` if that is unknown.
fn applies_to(t: &mut Typer<'_>, (s, prefix): Member, proto: &ViewProto, ctx: Ctx) -> Option<bool> {
    if proto.names.is_empty() {
        return t.applicable(s, prefix, proto.arg_types(), false, ArgMatch::Compatible, ctx);
    }
    let member = t.ref_type(prefix, s);
    let info = t.method_info(member)?;
    let info = t.u.strip_poly(info);
    let method = t.u.method(info)?;
    let params: Vec<String> = method.names().into_iter().map(|n| t.u.name(n).to_owned()).collect();
    let mut slots: Vec<Option<TypeId>> = vec![None; params.len()];
    for (i, (&arg, name)) in proto.arg_types().iter().zip(&proto.names).enumerate() {
        let at = name.as_ref().map_or(Some(i), |name| params.iter().position(|p| p == name));
        match at.and_then(|at| slots.get_mut(at)) {
            Some(slot) if slot.is_none() => *slot = Some(arg),
            _ => return Some(false),
        }
    }
    applicable_slots(t, s, prefix, &slots, false, ArgMatch::Compatible, ctx)
}

/// Constrains the type variables of converted `q` by the only member `name` that applies to the
/// arguments of `proto`, as `Ops[?A]` by `get(f: HasT => A)` to `A >: HasT#T` (dotty's
/// `FunProto.isMatchedBy` keeping the constraint of a successful view search); leaves them
/// unconstrained if several members apply.
pub fn constrain_by_member(t: &mut Typer<'_>, q: TNodeId, name: &str, proto: &ViewProto, ctx: Ctx) {
    let (tpe, args) = (t.tpd.tpe(q), proto.arg_types());
    let applying: Vec<Member> = called_members(t, tpe, name)
        .into_iter()
        .filter(|&m| {
            let (applies, clean) = t.speculatively(|t| applies_to(t, m, proto, ctx));
            applies == Some(true) && clean
        })
        .collect();
    if let [(s, prefix)] = applying[..]
        && proto.names.is_empty()
    {
        t.applicable_constraining(s, prefix, args, ctx);
    }
}

/// Tells whether a member `name` of `q`, the tree converted by `c`, applies to the arguments of
/// `proto` without converting them, its result conforming to `pt` if it is a method of one clause,
/// also without what the scope of `c` does not know; `None` if that is unknown.
pub fn member_fits(
    t: &mut Typer<'_>,
    (c, q): (Candidate, TNodeId),
    name: &str,
    proto: &ViewProto,
    pt: Option<TypeId>,
    ctx: Ctx,
) -> Option<bool> {
    let tpe = t.tpd.tpe(q);
    let mut known = true;
    for (m, prefix) in called_members(t, tpe, name) {
        if takes_no_arguments(t, prefix, m) {
            continue;
        }
        match applies_to(t, (m, prefix), proto, ctx) {
            Some(true) => {}
            Some(false) => continue,
            None => {
                known = false;
                continue;
            }
        }
        let r = t.ref_type(prefix, m);
        let info = t.method_info(r).unwrap_or(r);
        let Some(pt) = pt else { return Some(true) };
        let instance = t.poly_instance(info, m, false);
        match t.u.method(instance).map(|m| m.result) {
            Some(result) if t.u.method(result).is_none() => {
                let conforms = |t: &mut Typer<'_>| t.unconstrained(|t| t.conforms(result, pt));
                if !t.fits_by_unseen_relations(c, conforms) && t.conforms(result, pt) {
                    return Some(true);
                }
            }
            _ => return Some(true),
        }
    }
    known.then_some(false)
}

/// Tells whether member `m` of `prefix` is a value or parameterless method whose type has no
/// `apply` member, so applies to no arguments.
fn takes_no_arguments(t: &mut Typer<'_>, prefix: Option<TypeId>, m: SymbolId) -> bool {
    let r = t.ref_type(prefix, m);
    let info = t.method_info(r).unwrap_or(r);
    let value = match *t.u.ty(info) {
        Type::Method { .. } | Type::Poly { .. } => return false,
        Type::ByName(v) => v,
        _ => info,
    };
    let value = t.u.widen(value);
    t.u.class_symbol(value).is_some() && t.type_members(value, nme::APPLY).is_empty()
}

/// Whether member `s` of `prefix` is a value or a method without parameters whose type has no
/// `apply`, which no arguments apply to, as `def end: Int` beside `def end(i: Int)` for
/// `m.end(g)` (dotty's `isApplicableType` of a value).
pub fn value_without_apply(t: &mut Typer<'_>, s: SymbolId, prefix: TypeId) -> bool {
    if !t.is_nullary(s) && t.u.symbol(s).kind != tasty::Kind::Val {
        return false;
    }
    let result = value_type(t, s, prefix);
    t.u.class_symbol(result).is_some() && t.non_private_members(result, nme::APPLY).is_empty()
}

/// Whether a view gives the value of member `s` of `prefix` an `apply`, as a `String` has one: the
/// arguments are then those of that `apply` (dotty's `tryInsertApplyOrImplicit`).
pub fn value_viewed_apply(t: &mut Typer<'_>, s: SymbolId, prefix: TypeId, ctx: Ctx) -> bool {
    let result = value_type(t, s, prefix);
    let value = t.tpd.node(Tree::TypeTree { inferred: true }, Span::NONE, Some(result), None);
    !matches!(t.viewed(value, Goal::Member(nme::APPLY), ctx), Ok(None))
}

/// Determines the type of the value of `s`, a value or a method without parameters of `prefix`.
fn value_type(t: &mut Typer<'_>, s: SymbolId, prefix: TypeId) -> TypeId {
    let info = t.u.member_info(prefix, s);
    t.u.by_name(info).unwrap_or_else(|| t.u.result_type(info))
}
