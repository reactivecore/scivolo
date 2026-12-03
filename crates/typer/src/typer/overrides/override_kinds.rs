// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! The kinds of members dotty's `checkOverride` lets override one another: finality, variables,
//! stability and laziness; the error for overriding a final member.

use super::super::Typer;
use super::super::stability::is_stable_member;
use syntax::ast::Span;
use syntax::diag::{Message, MessageId};
use tasty::defn::EXPERIMENTAL;
use tasty::tags::{EXTENSION, INLINE, LAZY, MUTABLE, OBJECT, OVERRIDE};
use tasty::{Kind, SymbolId, TypeId};

/// The `OverrideError` code (E164).
const OVERRIDE_ERROR: u16 = 164;

/// The annotation that keeps a member public in the class files.
const PUBLIC_IN_BINARY: &str = "scala.annotation.publicInBinary";

/// The annotation of a preview feature.
const PREVIEW: &str = "scala.annotation.internal.preview";

/// Determines whether base member `m` is final for overriding (dotty's `isEffectivelyFinal`):
/// final, one of `Object`'s monitor methods, an object or a concrete inline method.
pub fn is_final_for_override(t: &Typer<'_>, m: SymbolId) -> bool {
    let flags = t.u.symbol(m).flags;
    t.u.is_final_as_in_jdk(m) || flags.has(OBJECT) || flags.has(INLINE) && t.is_concrete(m)
}

/// Reports declaration `d` of a class, seen from `site`, overriding final member `m` (dotty's
/// `checkOverride` case (1.2), `cannot override final member`), as for
/// `class A { override def wait(): Unit = () }`, placed as `report_override_error` does;
/// noted for `report_refchecks_errors`.
pub fn report_final_override(t: &mut Typer<'_>, site: TypeId, (d, m): (SymbolId, SymbolId), span: Span) {
    let located = located(t, m);
    report_override_error(t, site, (d, m), span, &format!("cannot override final member {located}"));
}

/// Shows member `m` with its owner, as `method f in class A`.
pub fn located(t: &mut Typer<'_>, m: SymbolId) -> String {
    match t.u.symbol(m).owner {
        Some(o) => format!("{} in {}", t.syms.described(t.u, m), t.syms.described(t.u, o)),
        None => t.syms.described(t.u, m),
    }
}

/// Reports declaration `d` of a class, seen from `site`, overriding member `m` against the rule
/// `reason` breaks (dotty's `overrideError`, E164), as `is an extension method, cannot override
/// a normal method`; at the name of `d`'s definition if the class of `site` declares `d`, else
/// at `span` with `d`'s owner shown; noted for `report_refchecks_errors`.
pub fn report_override_error(
    t: &mut Typer<'_>,
    site: TypeId,
    (d, m): (SymbolId, SymbolId),
    span: Span,
    reason: &str,
) {
    let shown = |t: &mut Typer<'_>, s: SymbolId| {
        let kind = t.u.symbol(s).kind;
        if t.u.symbol(s).flags.has(OBJECT) || kind == Kind::Class {
            return String::new();
        }
        let info = t.u.member_info(site, s);
        if kind == Kind::Type {
            let bounds = t.u.show_user(info).trim().to_string();
            return match *t.u.ty(info) {
                tasty::Type::Bounds(..) if !bounds.is_empty() => format!(" with bounds {bounds}"),
                _ => String::new(),
            };
        }
        let parameterless = t.u.symbol(s).kind == Kind::Def && t.u.param_clauses(info).is_empty();
        let info = if parameterless { t.u.intern_type(tasty::Type::ByName(info)) } else { info };
        format!(" of type {}", t.u.show_user(info))
    };
    let (other, member) = (shown(t, m), shown(t, d));
    let own = t.u.symbol(d).owner.is_some_and(|o| t.u.class_symbol(site) == Some(o));
    let located_m = located(t, m);
    let described = if own { t.syms.described(t.u, d) } else { located(t, d) };
    let (od, om) = (t.u.symbol(d).owner, t.u.symbol(m).owner);
    let concrete_over_abstract = t.is_concrete(d)
        && !t.is_concrete(m)
        && matches!((om, od), (Some(om), Some(od)) if t.u.derives_from(om, od));
    let note = match concrete_over_abstract {
        true => format!(
            "\n(Note that {located_m}{other} is abstract,\nand is therefore overridden by concrete {}{member})",
            located(t, d)
        ),
        false => String::new(),
    };
    let text = format!("error overriding {located_m}{other};\n  {described}{member} {reason}{note}");
    let tree = t.syms.def_trees.get(&d).copied().filter(|_| own);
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

/// The rule of dotty's `checkOverride` that member `d` breaks overriding member `m` by being an
/// extension method or not (1.3), or by its `@experimental`, `@publicInBinary` or `@preview`
/// mark (1.13 to 1.15), if it breaks one.
pub fn marking_error(t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> Option<&'static str> {
    let (ed, em) = (t.u.symbol(d).flags.has(EXTENSION), t.u.symbol(m).flags.has(EXTENSION));
    let marked = |t: &mut Typer<'_>, s: SymbolId, full: &str| {
        let owner = t.u.symbol(s).owner.filter(|&o| t.u.is_class(o));
        t.u.is_annotated(s, full) || owner.is_some_and(|o| t.u.is_annotated(o, full))
    };
    if ed && !em {
        Some("is an extension method, cannot override a normal method")
    } else if em && !ed {
        Some("is a normal method, cannot override an extension method")
    } else if t.u.is_annotated(d, EXPERIMENTAL) && !marked(t, m, EXPERIMENTAL) {
        Some("may not override non-experimental member")
    } else if t.u.is_annotated(m, PUBLIC_IN_BINARY) && !t.u.is_annotated(d, PUBLIC_IN_BINARY) {
        Some("also needs to be declared with @publicInBinary")
    } else if t.u.is_annotated(d, PREVIEW) && !marked(t, m, PREVIEW) {
        Some("may not override non-preview member")
    } else {
        None
    }
}
