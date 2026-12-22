// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The alternatives of a qualifier that have the member selected of it (dotty's
//! `SelectionProto.isMatchedBy`).

use super::Resolution;
use super::applicability::ArgMatch;
use super::named::applicable_to_proto;
use super::normalized::normalized;
use super::poly_instances::poly_instance;
use crate::ctx::Ctx;
use crate::tpd::Tree as T;
use crate::typer::implicits::Goal;
use crate::typer::{Pt, Refusal, Typer};
use syntax::ast::Span;
use syntax::names::Name;
use tasty::{SymbolId, Type, TypeId, TypeVars};

/// Why a qualifier is not resolved when its values and its methods taking parameters have the
/// member selected, which dotty tells apart by what is expected of the member.
const MEMBER_OF_BOTH: Refusal =
    Refusal::gap("overloaded qualifier whose values and methods have the selected member");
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
    /// `Any` or `Object`.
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

impl Resolution {
    /// Checks whether the result of method `alt` after its first clause, its type parameters
    /// made type variables, has the term member `name` that `expected` applies or types, also by
    /// an implicit conversion or an extension method, as `by` of `p(1).by(2)` for
    /// `trait X { def by(i: Int) }` (dotty's `SelectionProto.isMatchedBy` or `viewExists` with
    /// the deepened prototype); the constraint unchanged. Where the arguments of `expected` are
    /// not typed speculatively (`explored_arg_types`), a member of that name suffices. Without
    /// `views`, neither the arguments nor the result are converted, as in dotty's first round
    /// of `resolveOverloaded` without implicits.
    pub fn result_has_member(
        self,
        t: &mut Typer,
        alt: SymbolId,
        (name, expected): (Name, Pt),
        views: bool,
    ) -> Result<bool, Refusal> {
        let text = t.text(name).to_owned();
        let applied = match expected {
            Pt::Fun(proto) => t.explored_arg_types(proto).map(|args| (proto, args)),
            _ => None,
        };
        t.unconstrained(|t| {
            let info = self.alt_type(t, alt);
            let info = poly_instance(t, info, alt, false);
            let Some(result) = t.u.method(info).map(|m| m.result) else { return Ok(true) };
            let named = has_term_member(t, (alt, result), &text, None, views, self.ctx)?;
            let applies = match (&applied, named) {
                (Some((proto, args)), true) => {
                    has_term_member(t, (alt, result), &text, Some((*proto, args)), views, self.ctx)?
                }
                (_, named) => named,
            };
            if applies || !views {
                return Ok(applies);
            }
            view_member(t, result, &text, expected, self.ctx)
        })
    }
}

/// Checks whether an implicit conversion or an extension method in the implicit scope gives a
/// value of type `result` a member `text` that `expected` applies or types (dotty's
/// `viewExists` with a `SelectionProto`), its diagnostics dropped; refuses an unsure search.
fn view_member(t: &mut Typer, result: TypeId, text: &str, expected: Pt, ctx: Ctx) -> Result<bool, Refusal> {
    let dummy = t.tpd.node(T::TypeTree { inferred: true }, Span::NONE, Some(result), None);
    let tried = t.explored(|t| t.viewed(dummy, Goal::of_select(text, expected), ctx));
    match tried.result {
        Ok(found) if tried.clean && !tried.erred() => Ok(found.is_some()),
        _ => Err(UNDECIDED),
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
    if has_term_member(t, (alt, tp), text, applied, true, ctx)? {
        return Ok(true);
    }
    match t.u.method(tp) {
        Some(m) if m.params.is_empty() && !m.implicit => {
            has_term_member(t, (alt, m.result), text, applied, true, ctx)
        }
        _ => Ok(false),
    }
}

/// Checks whether type `tp` of `alt`, normalized, has a term member named `text`, applicable
/// to the arguments `applied` if given, through implicit conversions if `views` (dotty's
/// `normalizedCompatible` with the member's `FunProto`), or has unknown members; refuses an
/// undecided applicability.
fn has_term_member(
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
        let members: Vec<SymbolId> =
            t.type_members(norm, text).into_iter().filter(|&m| !t.u.is_type_symbol(m)).collect();
        let applies = match applied {
            None => Some(!members.is_empty()),
            Some(args) => members.iter().try_fold(false, |any, &m| {
                Some(any | applicable_to_proto(t, m, Some(norm), args, views, ArgMatch::Compatible, ctx)?)
            }),
        };
        applies.ok_or(UNDECIDED)
    })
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

/// Checks whether `Any`, `AnyRef` or `Object` declares a term named `text`.
fn is_universal(t: &mut Typer, text: &str) -> bool {
    let d = t.defn;
    [d.any, d.any_ref, d.object].into_iter().any(|c| {
        let decls = t.u.decls_named(c, text);
        decls.into_iter().any(|m| !t.u.is_type_symbol(m))
    })
}
