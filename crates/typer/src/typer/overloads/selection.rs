// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The alternatives of a qualifier that have the member selected of it (dotty's
//! `SelectionProto.isMatchedBy`).

use super::Resolution;
use super::applicability::ArgMatch;
use super::named::applicable_to_proto;
use super::normalized::normalized;
use crate::ctx::Ctx;
use crate::typer::{Pt, Refusal, Typer};
use syntax::names::Name;
use tasty::{SymbolId, Type, TypeId};

/// Why a qualifier is not resolved when its values and its methods taking parameters have the
/// member selected, which dotty tells apart by what is expected of the member.
const MEMBER_OF_BOTH: Refusal =
    Refusal::gap("overloaded qualifier whose values and methods have the selected member");
/// Why a qualifier is not resolved when an alternative's type is undetermined.
const UNDETERMINED: Refusal = Refusal::gap("overloaded qualifier of an undetermined type");
/// Why a qualifier is not resolved when whether its member applies to the arguments is undecided.
const UNDECIDED: Refusal = Refusal::gap("overloaded qualifier whose member's applicability is undecided");

/// The arguments a selected member is applied to: the index of their `FunProto` and their types.
type Applied<'a> = Option<(usize, &'a [TypeId])>;

impl Resolution {
    /// Keeps the alternatives of `alts` whose types, normalized, have term member `name`, as
    /// `f(x: Int): Int` for `f.andThen(g)` beside `def f: Int` (dotty's `isMatchedBy` of a
    /// `SelectionProto`). Where values and methods taking parameters have it, keeps the values
    /// whose member applies to the arguments `expected` supplies, as the object of an
    /// `implicit class C` for `C.apply(x)`, as dotty's `narrowMostSpecific` prefers a value to a
    /// method. Refuses values beside methods that have it otherwise, unless it is a member of
    /// `Any` or `Object`, and alternatives of undetermined types.
    pub fn having_member(
        self,
        t: &mut Typer,
        alts: &[SymbolId],
        (name, expected): (Name, Pt),
    ) -> Result<Vec<SymbolId>, Refusal> {
        let text = t.text(name).to_owned();
        let mut found = Vec::new();
        for &s in alts {
            let tp = self.alt_type(t, s);
            if has_member(t, (s, tp), &text, None, self.ctx)? {
                found.push((s, takes_params(t, tp)));
            }
        }
        let both = |f: &[(SymbolId, bool)]| f.iter().any(|a| a.1) && f.iter().any(|a| !a.1);
        if both(&found) && !is_universal(t, &text) {
            let Pt::Fun(proto) = expected else { return Err(MEMBER_OF_BOTH) };
            let arg_types = self.proto_arg_types(t, proto, &[])?;
            let mut applying = Vec::new();
            for &(s, takes) in found.iter().filter(|a| !a.1) {
                let tp = self.alt_type(t, s);
                if has_member(t, (s, tp), &text, Some((proto, &arg_types)), self.ctx)? {
                    applying.push((s, takes));
                }
            }
            if applying.is_empty() {
                return Err(MEMBER_OF_BOTH);
            }
            found = applying;
        }
        Ok(found.into_iter().map(|(s, _)| s).collect())
    }
}

/// Checks whether alternative type `tp` is a method whose first clause takes explicit parameters.
pub fn takes_params(t: &Typer, tp: TypeId) -> bool {
    t.u.method(t.u.strip_poly(tp)).is_some_and(|m| !m.implicit && !m.params.is_empty())
}

/// Checks whether alternative `alt` of type `tp`, normalized, has a term member named `text`,
/// applicable to the arguments `applied` if given: a method with an empty parameter list as a
/// function, else its result (dotty's `normalize` against a `SelectionProto`).
fn has_member(
    t: &mut Typer,
    (alt, tp): (SymbolId, TypeId),
    text: &str,
    applied: Applied,
    ctx: Ctx,
) -> Result<bool, Refusal> {
    if has_term_member(t, (alt, tp), text, applied, ctx)? {
        return Ok(true);
    }
    match t.u.method(tp) {
        Some(m) if m.params.is_empty() && !m.implicit => {
            has_term_member(t, (alt, m.result), text, applied, ctx)
        }
        _ => Ok(false),
    }
}

/// Checks whether type `tp` of `alt`, normalized, has a term member named `text`, applicable
/// through implicit conversions to the arguments `applied` if given (dotty's
/// `normalizedCompatible` with the member's `FunProto`); refuses an undetermined type variable
/// and an undecided applicability.
fn has_term_member(
    t: &mut Typer,
    (alt, tp): (SymbolId, TypeId),
    text: &str,
    applied: Applied,
    ctx: Ctx,
) -> Result<bool, Refusal> {
    let before = t.constraint.attempt();
    let found = normalized(t, tp, alt, Pt::Any).map(|norm| {
        let norm = t.zonk(norm);
        let members: Vec<SymbolId> =
            t.type_members(norm, text).into_iter().filter(|&m| !t.u.is_type_symbol(m)).collect();
        let unknown = matches!(t.u.ty(norm), Type::Var(_));
        let applies = match applied {
            None => Some(!members.is_empty()),
            Some(args) => members.iter().try_fold(false, |any, &m| {
                Some(any | applicable_to_proto(t, m, Some(norm), args, true, ArgMatch::Compatible, ctx)?)
            }),
        };
        (unknown, applies)
    });
    t.constraint.abandon(before);
    match found? {
        (true, _) => Err(UNDETERMINED),
        (false, None) => Err(UNDECIDED),
        (false, Some(found)) => Ok(found),
    }
}

/// Checks whether `Any`, `AnyRef` or `Object` declares a term named `text`.
fn is_universal(t: &mut Typer, text: &str) -> bool {
    let d = t.defn;
    [d.any, d.any_ref, d.object].into_iter().any(|c| {
        let decls = t.u.decls_named(c, text);
        decls.into_iter().any(|m| !t.u.is_type_symbol(m))
    })
}
