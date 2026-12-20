// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! An overloaded method against the `apply` members of other alternatives' results (dotty's
//! `resolveOverloaded` with `applyMembers`, `compare`).

use super::Resolution;
use super::alternatives::size_fits;
use super::applicability::{ArgMatch, applicable, rigid_param_types};
use super::named::applicable_to_proto;
use super::result_applies::params_approximated;
use crate::typer::Typer;
use tasty::tags::EXTENSION;
use tasty::{SymbolId, TypeId};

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
    /// `info: Informer` whose `apply` takes more arguments (dotty's `compareOwner`, `compare`);
    /// false for an extension method, which is never as good as a method that is none.
    pub fn wins_over_applies(
        self,
        t: &mut Typer,
        m: SymbolId,
        applies: &[ApplyMember],
        proto: usize,
    ) -> bool {
        let Some(owner) = t.u.symbol(m).owner else { return false };
        if t.u.symbol(m).flags.has(EXTENSION) {
            return false;
        }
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
                || !better && self.takes_params_of_apply(t, m, member)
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

    /// Checks whether the `apply` of `member` takes the parameter types of method `m`, its own
    /// type parameters inferred and those of the alternative wildcards (dotty's `isAsGood(m,
    /// apply)`); false if `m` has a repeated parameter.
    fn apply_takes_params_of(self, t: &mut Typer, m: SymbolId, member: ApplyMember) -> bool {
        let Some((params, false)) = rigid_param_types(t, m, self.prefix) else { return false };
        let value = params_approximated(t, member);
        let compatible = ArgMatch::Compatible;
        applicable(t, member.apply, Some(value), &params, false, compatible, self.ctx) == Some(true)
    }

    /// Checks whether method `m` takes the parameter types of the `apply` of `member` (dotty's
    /// `isAsGood(apply, m)`); of an `apply` with a repeated parameter, or where undecided, as many
    /// arguments as it.
    fn takes_params_of_apply(self, t: &mut Typer, m: SymbolId, member: ApplyMember) -> bool {
        let value = params_approximated(t, member);
        let Some((params, repeated)) = rigid_param_types(t, member.apply, Some(value)) else { return true };
        let decided = match repeated {
            true => None,
            false => applicable(t, m, self.prefix, &params, false, ArgMatch::Compatible, self.ctx),
        };
        decided.unwrap_or_else(|| {
            let info = t.u.info(m);
            let clause = t.u.param_clauses(info).into_iter().next();
            clause.is_none_or(|(_, own)| size_fits(t, m, &own, params.len()))
        })
    }
}
