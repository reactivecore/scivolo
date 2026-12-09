// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! An overloaded method against the `apply` members of other alternatives' results (dotty's
//! `resolveOverloaded` with `applyMembers`, `compare`).

use super::Resolution;
use super::alternatives::size_fits;
use super::applicability::{ArgMatch, rigid_param_types};
use super::named::applicable_to_proto;
use crate::typer::Typer;
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

/// An `apply` member of the result of a parameterless alternative, as `apply` of `f` in
/// `def f: Int => Int`.
#[derive(Clone, Copy)]
pub struct ApplyMember {
    /// The `apply` method.
    pub apply: SymbolId,
    /// The result type `apply` is a member of.
    pub value: TypeId,
    /// The type of the alternative.
    pub info: TypeId,
}

impl Resolution {
    /// Checks whether method `m` applies to the arguments of `proto` and is better than the
    /// `apply` members `applies`, as `def f(x: Int)` against `def f: Int => Int`: as specific as
    /// each of them, and by its owner, a module whose companion class derives from theirs, or
    /// with owners unrelated, as `info(name: String)` of a class beside an inherited
    /// `info: Informer` whose `apply` takes more arguments (dotty's `compareOwner`, `compare`).
    pub fn wins_over_applies(
        self,
        t: &mut Typer,
        m: SymbolId,
        applies: &[ApplyMember],
        proto: usize,
    ) -> bool {
        let Some(owner) = t.u.symbol(m).owner else { return false };
        let class = match t.u.is_module_class(owner) {
            true => t.u.companion_class(owner),
            false => None,
        };
        for &member in applies {
            let Some(a_owner) = t.u.symbol(member.apply).owner else { return false };
            let derives = |t: &mut Typer, c: SymbolId| c != a_owner && t.u.derives_from(c, a_owner);
            let better = derives(t, owner) || class.is_some_and(|c| derives(t, c));
            if t.u.derives_from(a_owner, owner)
                || t.u.is_module_class(a_owner)
                || !self.apply_takes_params_of(t, m, member)
                || !better && takes_params_of_apply(t, m, member)
            {
                return false;
            }
        }
        let Ok(arg_types) = self.proto_arg_types(t, proto, &self.members(&[m])) else { return false };
        let ctx = t.protos[proto].ctx;
        applicable_to_proto(t, m, self.prefix, (proto, &arg_types), false, ArgMatch::CompatibleCap, ctx)
            == Some(true)
    }

    /// Checks whether method `m` applies to the arguments of `proto` without implicit conversions
    /// and none of the `apply` members `applies` does, as `def f(t: Tree)` beside `def f: Seq[A]`
    /// for `f(tree)`, so that the first round of dotty's `resolveOverloaded` keeps `m` alone;
    /// false beside polymorphic alternatives with `apply` members.
    pub fn alone_applicable(self, t: &mut Typer, m: SymbolId, applies: &[ApplyMember], proto: usize) -> bool {
        if applies.iter().any(|a| t.u.poly(a.info).is_some()) {
            return false;
        }
        let Ok(arg_types) = self.proto_arg_types(t, proto, &self.members(&[m])) else { return false };
        let ctx = t.protos[proto].ctx;
        let cap = ArgMatch::CompatibleCap;
        if applicable_to_proto(t, m, self.prefix, (proto, &arg_types), false, cap, ctx) != Some(true) {
            return false;
        }
        applies.iter().all(|a| {
            applicable_to_proto(t, a.apply, Some(a.value), (proto, &arg_types), false, cap, ctx)
                == Some(false)
        })
    }

    /// Checks whether none of `methods` applies to the arguments of `proto` and an `apply` member
    /// of `applies` does, as `def f: List[Byte] => List[Byte]` beside `def f(b: Array[Byte])` for
    /// `f(list)`, so that dotty's `resolveOverloaded` keeps only that `apply`; false beside
    /// polymorphic alternatives with `apply` members.
    pub fn applies_alone(
        self,
        t: &mut Typer,
        methods: &[SymbolId],
        applies: &[ApplyMember],
        proto: usize,
    ) -> bool {
        if methods.is_empty() || applies.iter().any(|a| t.u.poly(a.info).is_some()) {
            return false;
        }
        let Ok(arg_types) = self.proto_arg_types(t, proto, &self.members(methods)) else { return false };
        let ctx = t.protos[proto].ctx;
        let cap = ArgMatch::CompatibleCap;
        let inapplicable = methods.iter().all(|&m| {
            applicable_to_proto(t, m, self.prefix, (proto, &arg_types), false, cap, ctx) == Some(false)
        });
        inapplicable
            && applies.iter().any(|a| {
                applicable_to_proto(t, a.apply, Some(a.value), (proto, &arg_types), false, cap, ctx)
                    == Some(true)
            })
    }

    /// Checks whether the `apply` of `member` takes the parameter types of method `m`, its further
    /// parameters by default (dotty's `isAsSpecific(m, apply)`); a type parameter of the
    /// alternative bounded by `Any` takes any type, any other part of its parameters none.
    fn apply_takes_params_of(self, t: &mut Typer, m: SymbolId, member: ApplyMember) -> bool {
        let ApplyMember { apply, value, info } = member;
        let Some((pm, false)) = rigid_param_types(t, m, self.prefix) else { return false };
        let seen = t.u.member_info(value, apply);
        let seen = t.resolve_class_params(seen);
        let Some((_, pa)) = t.u.param_clauses(seen).into_iter().next() else { return false };
        let defaults = t.default_params(apply);
        if pa.len() < pm.len() || (pm.len()..pa.len()).any(|i| !defaults.get(i).copied().unwrap_or(false)) {
            return false;
        }

        let poly = t.u.poly(info).map(|p| (p.binder, p.params.to_vec()));
        let alt_param = |u: &mut Universe, x: TypeId| match *u.ty(x) {
            Type::Sym(None, s) if u.symbol(s).kind == Kind::TypeParam => {
                u.symbol(s).owner.is_some_and(|o| u.info(o) == info).then(|| u.info(s))
            }
            _ => None,
        };
        for (&p, &a) in pm.iter().zip(&pa) {
            let bounds = match t.u.param_ref(a) {
                Some((b, i)) => poly.as_ref().filter(|(pb, _)| *pb == b).map(|(_, ps)| ps[i as usize].1),
                None => alt_param(t.u, a),
            };
            if let Some(bounds) = bounds {
                let Some((_, hi)) = t.u.bounds(bounds) else { return false };
                if !t.is_exactly_any(hi) {
                    return false;
                }
                continue;
            }
            let mut mentions = false;
            t.u.map_type(a, &mut |u, part| {
                mentions |=
                    u.param_ref(part).is_some_and(|(b, _)| poly.as_ref().is_some_and(|(pb, _)| *pb == b))
                        || alt_param(u, part).is_some();
                None
            });
            if mentions || !t.types().conforms_unlifted(p, a) {
                return false;
            }
        }
        true
    }
}

/// Checks whether method `m` may be as specific as the `apply` of `member` (dotty's
/// `isAsSpecific(apply, m)`): false only if `m` cannot take as many arguments as the first
/// clause of the `apply`.
fn takes_params_of_apply(t: &mut Typer, m: SymbolId, member: ApplyMember) -> bool {
    let seen = t.u.member_info(member.value, member.apply);
    let Some((_, pa)) = t.u.param_clauses(seen).into_iter().next() else { return true };
    let info = t.u.info(m);
    let Some((_, pm)) = t.u.param_clauses(info).into_iter().next() else { return true };
    size_fits(t, m, &pm, pa.len())
}
