// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The members of a conversion's result a call is matched with.

use super::super::super::Typer;
use super::super::super::overloads::{Member, leading_implicit, undefaulted_alternative};
use super::Goal;
use crate::ctx::Ctx;
use crate::protected_access::javalib_only;
use names::nme;
use tasty::tags::{PROTECTED, PROTECTEDqualified};
use tasty::{SymbolId, Type, TypeId};

/// Finds the members `name` of `tpe` a conversion to `tpe` offers, private ones only if there is no
/// other, as `val n` of `M` for `class M2(n: String) extends M(n)` (dotty's `nonPrivateMember`).
pub fn offered_members(t: &mut Typer<'_>, tpe: TypeId, name: &str) -> Vec<SymbolId> {
    let found = t.type_members(tpe, name);
    if !found.iter().all(|&m| t.u.symbol(m).is_private()) {
        return found;
    }
    let inherited = t.non_private_members(tpe, name);
    if inherited.is_empty() { found } else { inherited }
}

/// Finds what members `name` of `tpe` a call is matched with, each with its prefix, none if it is a
/// copy (dotty's `normalize` with a `FunProto`):
/// - `def m(using C)(s: String)` without its `using` clause, also where the call passes one;
/// - `def m(using C): F` with a value `F` as the `apply` of `F`;
/// - a method `normalize` changes without its default arguments, as `def m[T](t: T, i: Int = 1)`.
pub fn called_members(t: &mut Typer<'_>, tpe: TypeId, name: &str) -> Vec<Member> {
    let mut called = Vec::new();
    for s in offered_members(t, tpe, name) {
        let member = t.u.intern_type(Type::Sym(Some(tpe), s));
        let info = t.method_info(member).unwrap_or(member);
        if leading_implicit(t.u, s).is_none() {
            let copied = t.has_defaults(s) && !is_normalized(t, info, s);
            called.push(if copied { (undefaulted_alternative(t, s, info), None) } else { (s, Some(tpe)) });
            continue;
        }
        let (info, _) = t.strip_implicit_clauses(info, s);
        if matches!(t.u.ty(info), Type::Method { .. } | Type::Poly { .. }) {
            called.push((undefaulted_alternative(t, s, info), None));
        } else {
            called.extend(t.non_private_members(info, nme::APPLY).into_iter().map(|a| (a, Some(info))));
        }
    }
    called
}

/// Tells whether dotty's `normalize` with a `FunProto` leaves type `info` of method `meth` as it is:
/// it has no type parameters, and neither a `using` clause nor a context function result, unless its
/// result depends on its parameters.
fn is_normalized(t: &mut Typer<'_>, info: TypeId, meth: SymbolId) -> bool {
    match *t.u.ty(info) {
        Type::Poly { .. } | Type::Method { implicit: true, .. } => false,
        Type::Method { binder, result, .. } => {
            t.mentions_params(result, binder, Some(meth)) || is_normalized(t, result, meth)
        }
        _ => !t.is_context_function_type(info),
    }
}

/// Tells whether member `m` of a conversion's `result` lets the conversion serve its selection: not
/// private, and accessible or protected (dotty's `isAccessibleFrom` with `superAccess`), a
/// protected member that javalib adds to a JDK class only where it is accessible.
pub fn selectable_after_view(t: &mut Typer<'_>, m: SymbolId, result: TypeId, ctx: Ctx) -> bool {
    let s = t.u.symbol(m);
    if s.is_private() {
        return false;
    }
    let protected = s.flags.has(PROTECTED) || s.flags.has(PROTECTEDqualified);
    protected && !javalib_only(t.u, m) || t.is_accessible_from(m, Some(result), ctx)
}

/// Tells whether member `m` of a conversion's result takes parameters where `goal` selects another
/// member of it than `apply`, which would need an eta-expansion and a view (dotty's
/// `IgnoredProto.isMatchedBy`).
pub fn takes_params(t: &mut Typer<'_>, m: SymbolId, goal: Goal) -> bool {
    let Goal::Selected(_, (selected, _)) = goal else { return false };
    let info = t.u.info(m);
    let info = t.u.strip_poly(info);
    t.text(selected) != nme::APPLY && t.u.method(info).is_some_and(|m| !m.implicit && !m.params.is_empty())
}
