// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Whether a reference, normalized, has the member selected of it (dotty's
//! `SelectionProto.isMatchedBy`).

use super::applicability::ArgMatch;
use super::named::applicable_to_proto;
use super::normalized::normalized;
use super::poly_instances::poly_instance;
use crate::ctx::Ctx;
use crate::typer::{Pt, Refusal, Typer};
use tasty::tags::PROTECTED;
use tasty::{SymbolId, Type, TypeId, TypeVars};

/// Why a qualifier is not resolved when whether its member applies to the arguments is undecided.
pub const UNDECIDED: Refusal = Refusal::gap("overloaded qualifier whose member's applicability is undecided");

/// The arguments a selected member is applied to: the index of their `FunProto` and their types.
pub type Applied<'a> = Option<(usize, &'a [TypeId])>;

/// Checks whether alternative `alt` of type `tp`, normalized, has a term member named `text`,
/// applicable to the arguments `applied` if given, through implicit conversions if `views`: a
/// method with an empty parameter list as a function, else its result (dotty's `normalize`
/// against a `SelectionProto`). The constraint stays unchanged.
pub fn has_member(
    t: &mut Typer,
    (alt, tp): (SymbolId, TypeId),
    text: &str,
    applied: Applied,
    views: bool,
    ctx: Ctx,
) -> Result<bool, Refusal> {
    if has_term_member(t, (alt, tp), text, applied, views, ctx)? {
        return Ok(true);
    }
    t.unconstrained(|t| {
        let instance = poly_instance(t, tp, alt, false);
        match t.u.method(instance) {
            Some(m) if m.params.is_empty() && !m.implicit => {
                has_term_member(t, (alt, m.result), text, applied, views, ctx)
            }
            _ => Ok(false),
        }
    })
}

/// Checks whether type `tp` of `alt`, normalized, has a term member named `text`, applicable
/// to the arguments `applied` if given, through implicit conversions if `views` (dotty's
/// `normalizedCompatible` with the member's `FunProto`), or has unknown members; refuses an
/// undecided applicability.
pub fn has_term_member(
    t: &mut Typer,
    (alt, tp): (SymbolId, TypeId),
    text: &str,
    applied: Applied,
    views: bool,
    ctx: Ctx,
) -> Result<bool, Refusal> {
    t.unconstrained(|t| {
        let norm = normalized(t, tp, alt, Pt::Any)?;
        let norm = t.zonk(norm);
        if has_unknown_members(t, norm) {
            return Ok(true);
        }
        let members: Vec<SymbolId> = t
            .type_members(norm, text)
            .into_iter()
            .filter(|&m| !t.u.is_type_symbol(m) && may_select(t, m, norm, ctx))
            .collect();
        let applies = match applied {
            None => Some(!members.is_empty()),
            Some(args) => members.iter().try_fold(false, |any, &m| {
                Some(any | applicable_to_proto(t, m, Some(norm), args, views, ArgMatch::Compatible, ctx)?)
            }),
        };
        applies.ok_or(UNDECIDED)
    })
}

/// Checks whether member `m` of `prefix` is protected or accessible in `ctx` (dotty's
/// `isAccessibleFrom` with `superAccess`).
fn may_select(t: &mut Typer, m: SymbolId, prefix: TypeId, ctx: Ctx) -> bool {
    t.u.symbol(m).flags.has(PROTECTED) || t.is_accessible_from(m, Some(prefix), ctx)
}

/// Checks whether the members of `tp` are not known yet: of `Nothing`, a wildcard, or a type
/// variable, applied or not, whose lower bound's are not (dotty's `hasUnknownMembers`).
fn has_unknown_members(t: &mut Typer, tp: TypeId) -> bool {
    let tp = t.zonk(tp);
    let tp = t.u.dealias(tp);
    match *t.u.ty(tp) {
        Type::Var(v) => {
            let (lo, _) = t.constraint.bounds(v);
            has_unknown_members(t, lo)
        }
        Type::Applied(tycon, _) => has_unknown_members(t, tycon),
        Type::Wildcard(_) => true,
        _ => t.u.sym_of(tp) == Some(t.u.defn().nothing),
    }
}
