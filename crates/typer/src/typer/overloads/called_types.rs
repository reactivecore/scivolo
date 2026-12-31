// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Whether the members of a call's qualifier take its arguments (dotty's `isApplicableType` in
//! `FunProto.isMatchedBy`).

use super::applicability::{ArgMatch, applicable, param_types};
use super::mapped::mapped_alternative;
use super::named::applicable_to_proto;
use super::{Member, Resolution};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use crate::typer::{Pt, Typer};
use tasty::{SymbolId, TypeId};

/// The types of the arguments of `proto` if `all`, else of the elements of its tuple.
pub struct ArgTypes<'a> {
    pub proto: usize,
    pub types: &'a [TypeId],
    pub all: bool,
}

impl Typer<'_> {
    /// Checks whether one of `syms`, members of `prefix`, may take arguments of the types `args`,
    /// also through implicit conversions, a value by the `apply` members of its type, as
    /// `val f: Int => Int` takes `1`; so also if that is undecided. A constant is taken at the
    /// type of the lone member's parameter it converts to, as `1` for a `Long` (dotty's
    /// `adaptConstant`).
    pub fn members_take(
        &mut self,
        (syms, prefix): (&[SymbolId], TypeId),
        ArgTypes { proto, types, all }: ArgTypes,
        ctx: Ctx,
    ) -> bool {
        let resolution =
            Resolution { prefix: Some(prefix), pt: Pt::Fun(proto), ctx, member: None, tupling: false };
        let types = match syms {
            [s] => constants_adapted(self, (*s, prefix), proto, types),
            _ => types.to_vec(),
        };
        let arg_ctx = self.protos[proto].ctx;
        let taken = self.explored(|t| {
            let members = resolution.called_members(t, syms, proto);
            members.into_iter().any(|(alt, prefix)| {
                let takes = match all {
                    true => {
                        let args = (proto, &types[..]);
                        applicable_to_proto(t, alt, prefix, args, true, ArgMatch::CompatibleCap, arg_ctx)
                    }
                    false => applicable(t, alt, prefix, &types, true, ArgMatch::CompatibleCap, arg_ctx),
                };
                takes != Some(false)
            })
        });
        taken.result
    }
}

impl Resolution {
    /// Lists the methods a call of `alts` to the arguments of `proto` may be one of: those of
    /// `alts`, without leading `using` clauses, and the `apply` members of the values among them.
    fn called_members(self, t: &mut Typer, alts: &[SymbolId], proto: usize) -> Vec<Member> {
        let (values, methods): (Vec<_>, Vec<_>) =
            alts.iter().copied().partition(|&alt| self.applies_by_member(t, alt));
        let mut members = self.applied_members(t, &methods, proto);
        for value in values {
            let info = self.alt_type(t, value);
            for (apply, seen) in self.apply_members(t, value, info) {
                members.push((mapped_alternative(t, apply, seen, 0), None));
            }
        }
        members
    }
}

/// Gives `types`, those of constant arguments of `proto` that convert to their parameter of `alt`
/// as that parameter's type.
fn constants_adapted(
    t: &mut Typer<'_>,
    (alt, prefix): (SymbolId, TypeId),
    proto: usize,
    types: &[TypeId],
) -> Vec<TypeId> {
    let mut adapted = types.to_vec();
    let named = t.protos[proto].args.iter().any(|&a| t.arg_name(a).is_some());
    let typed: Vec<Option<TNodeId>> = t.protos[proto].typed.clone().filter(|_| !named).unwrap_or_default();
    let params = param_types(t, alt, Some(prefix), true).map_or_else(Vec::new, |(p, _)| p);
    for ((a, &p), ty) in typed.into_iter().zip(&params).zip(&mut adapted) {
        if let Some(c) = a.and_then(|a| t.constant_of(a))
            && t.convert_constant(&c, p).is_some()
        {
            *ty = p;
        }
    }
    adapted
}
