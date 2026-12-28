// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The members of a conversion's result a call is matched with.

use super::super::super::Typer;
use super::super::super::overloads::{Member, leading_implicit, undefaulted_alternative};
use super::ViewProto;
use names::nme;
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

/// Finds what members `name` of `tpe` a call to the arguments of `proto` is matched with, each with
/// its prefix, none if it is a copy (dotty's `normalize` with a `FunProto`):
/// - `def m(using C)(s: String)` without its `using` clause, unless the call passes one;
/// - `def m(using C): F` with a value `F` as the `apply` of `F`;
/// - a method `normalize` changes without its default arguments, as `def m[T](t: T, i: Int = 1)`.
pub fn called_members(t: &mut Typer<'_>, tpe: TypeId, name: &str, proto: &ViewProto) -> Vec<Member> {
    let mut called = Vec::new();
    for s in offered_members(t, tpe, name) {
        let member = t.u.intern_type(Type::Sym(Some(tpe), s));
        let info = t.method_info(member).unwrap_or(member);
        if proto.using || leading_implicit(t.u, s).is_none() {
            let copied = !proto.using && t.has_defaults(s) && !is_normalized(t, info, s);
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
