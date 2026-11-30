// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! The kinds of members dotty's `checkOverride` lets override one another: finality, variables,
//! stability and laziness; the error for overriding a final member.

use super::super::Typer;
use super::super::stability::is_stable_member;
use syntax::ast::Span;
use syntax::diag::{Message, MessageId};
use tasty::tags::{INLINE, LAZY, MUTABLE, OBJECT, OVERRIDE};
use tasty::{Kind, SymbolId, TypeId};

/// The `OverrideError` code (E164).
const OVERRIDE_ERROR: u16 = 164;

/// Determines whether base member `m` is final for overriding (dotty's `isEffectivelyFinal`):
/// final, one of `Object`'s monitor methods, an object or a concrete inline method.
pub fn is_final_for_override(t: &Typer<'_>, m: SymbolId) -> bool {
    let flags = t.u.symbol(m).flags;
    t.u.is_final_as_in_jdk(m) || flags.has(OBJECT) || flags.has(INLINE) && t.is_concrete(m)
}

/// Reports declaration `d` of a class, seen from `site`, overriding final member `m` (dotty's
/// `checkOverride` case (1.2), `cannot override final member`), as for
/// `class A { override def wait(): Unit = () }`; at the name of `d`'s definition, else at `span`;
/// noted for `report_refchecks_errors`.
pub fn report_final_override(t: &mut Typer<'_>, site: TypeId, (d, m): (SymbolId, SymbolId), span: Span) {
    let shown = |t: &mut Typer<'_>, s: SymbolId| {
        if t.u.symbol(s).flags.has(OBJECT) {
            return String::new();
        }
        let info = t.u.member_info(site, s);
        let parameterless = t.u.symbol(s).kind == Kind::Def && t.u.param_clauses(info).is_empty();
        let info = if parameterless { t.u.intern_type(tasty::Type::ByName(info)) } else { info };
        format!(" of type {}", t.u.show_user(info))
    };
    let (other, member) = (shown(t, m), shown(t, d));
    let located = match t.u.symbol(m).owner {
        Some(o) => format!("{} in {}", t.syms.described(t.u, m), t.syms.described(t.u, o)),
        None => t.syms.described(t.u, m),
    };
    let described = t.syms.described(t.u, d);
    let text = format!(
        "error overriding {located}{other};\n  {described}{member} cannot override final member {located}"
    );
    let tree = t.syms.def_trees.get(&d).copied();
    let at = tree.map_or(span, |tree| {
        let point = t.ast.span(tree).point();
        Span::new(point, point, point)
    });
    let id = MessageId { code: OVERRIDE_ERROR, kind: "Declaration", explained: false };
    t.refchecks_errors.push((at, Message { text, id: Some(id) }));
}

/// Why member `d` may not override member `m` of a base class, if it may not: `m` is an
/// overridden `var`, or `d` is a `def` or `var` overriding a `val`, an `object` overriding a
/// concrete `val`, or a `lazy val` overriding a `val` or the other way round.
pub fn kind_refusal(t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> Option<&'static str> {
    let (fd, fm) = (t.u.symbol(d).flags, t.u.symbol(m).flags);
    let m_value = t.u.symbol(m).kind != Kind::Def;
    let m_concrete = t.is_concrete(m);
    if fd.has(OVERRIDE) && m_value && fm.has(MUTABLE) {
        Some("override of a mutable variable")
    } else if is_stable_member(t.u, m) && !is_stable_member(t.u, d) {
        Some("unstable member overriding a stable value")
    } else if fd.has(OBJECT) && m_value && m_concrete && !fm.has(LAZY) {
        Some("object overriding a concrete non-lazy value")
    } else if fd.has(LAZY) && m_value && !fm.has(LAZY) {
        Some("lazy value overriding a non-lazy value")
    } else if fm.has(LAZY) && m_value && !fd.has(LAZY) && !fd.has(OBJECT) {
        Some("non-lazy value overriding a lazy value")
    } else {
        None
    }
}
