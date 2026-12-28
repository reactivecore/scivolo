// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! The kinds of members dotty's `checkOverride` lets override one another: finality, variables,
//! stability and laziness; the error for overriding a final member.

use super::super::Typer;
use super::super::stability::is_stable_member;
use super::UNCHECKED_OVERRIDE;
use crate::defn::PUBLIC_IN_BINARY;
use syntax::ast::Span;
use syntax::ast::flags as f;
use syntax::diag::{ErrorMessageId, Message, MessageId};
use tasty::defn::{EXPERIMENTAL, PREVIEW};
use tasty::tags::{EXTENSION, INLINE, LAZY, MUTABLE, OBJECT, OVERRIDE};
use tasty::{Kind, SymbolId, TypeId};

/// What dotty's `checkOverride` says of a member of a type that does not conform to the overridden
/// one's.
pub const INCOMPATIBLE: &str = "has incompatible type";

/// Determines whether base member `m` is final for overriding (dotty's `isEffectivelyFinal`):
/// final, one of `Object`'s monitor methods, an object or a concrete inline method.
pub fn is_final_for_override(t: &Typer<'_>, m: SymbolId) -> bool {
    let flags = t.u.symbol(m).flags;
    t.u.is_final_as_in_jdk(m) || flags.has(OBJECT) || flags.has(INLINE) && t.is_concrete(m)
}

/// Shows why no member overrides final member `m` (dotty's `checkOverride` case (1.2)), as for
/// `class A { override def wait(): Unit = () }`.
pub fn final_error(t: &mut Typer<'_>, m: SymbolId) -> String {
    format!("cannot override final member {}", located(t, m))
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
/// a normal method`; at the name of `d`'s definition or the selector of its export clause if
/// the class of `site` declares `d`, else
/// at `span` with `d`'s owner shown; noted for `report_refchecks_errors`.
pub fn report_override_error(
    t: &mut Typer<'_>,
    site: TypeId,
    (d, m): (SymbolId, SymbolId),
    span: Span,
    reason: &str,
) {
    let (other, member) = (of_type(t, site, m), of_type(t, site, d));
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
    let at = definition_span(t, d).filter(|_| own).unwrap_or(span).focus();
    let id = MessageId { code: ErrorMessageId::OverrideError, kind: "Declaration", explained: false };
    t.refchecks_error(at, Message { text, id: Some(id) });
}

/// Shows the type of member `s` seen from `site` as dotty's `infoString` appends it to the
/// member: ` of type => Int`, ` with bounds <: Int`, nothing for an object or a class.
pub fn of_type(t: &mut Typer<'_>, site: TypeId, s: SymbolId) -> String {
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
}

/// Determines the span of the definition of member `d`, or of the export selector that defines it.
pub fn definition_span(t: &Typer<'_>, d: SymbolId) -> Option<Span> {
    let forwarder = || t.exports.values().flat_map(|e| &e.forwarders).find(|f| f.sym == d).map(|f| f.span);
    t.syms.def_trees.get(&d).map(|&tree| t.ast.span(tree)).or_else(forwarder)
}

/// Determines the rule of dotty's `checkOverride` that the kind of member `d` breaks overriding
/// member `m` of a base class, if it breaks one: `m` is a `var` overridden with `override`, or `d`
/// is a `def` or `var` overriding a `val`, an `object` overriding a concrete `val`, or a `lazy val`
/// overriding a `val` or the other way round, or `m` is inline or a Scala 2 macro and `d` is not.
pub fn kind_error(t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> Option<&'static str> {
    let (fd, fm) = (t.u.symbol(d).flags, t.u.symbol(m).flags);
    let m_value = t.u.symbol(m).kind != Kind::Def;
    if m_value && fm.has(MUTABLE) && is_marked_override(t, d) {
        Some("cannot override a mutable variable")
    } else if is_stable_member(t.u, m) && !is_stable_member(t.u, d) {
        Some("needs to be a stable, immutable value")
    } else if fd.has(OBJECT) && m_value && t.is_concrete(m) && !fm.has(LAZY) {
        Some("may not override a concrete non-lazy value")
    } else if fd.has(LAZY) && !fd.has(OBJECT) && m_value && !fm.has(LAZY) {
        Some("may not override a non-lazy value")
    } else if fm.has(LAZY) && m_value && !fd.has(LAZY) && !fd.has(OBJECT) {
        Some("must be declared lazy to override a lazy value")
    } else if fm.has(INLINE) && !fd.has(INLINE) {
        Some("is not inline, cannot implement an inline method")
    } else if t.is_scala2_macro(m) && !t.is_scala2_macro(d) {
        Some("cannot be used here - only Scala-2 macros can override Scala-2 macros")
    } else {
        None
    }
}

/// Determines whether member `d` has `override`, `abstract override` or `@uncheckedOverride`.
pub fn is_marked_override(t: &mut Typer<'_>, d: SymbolId) -> bool {
    let flags = t.syms.flags.get(&d).copied().unwrap_or_default();
    flags.is_one_of(f::OVERRIDE.or(f::ABS_OVERRIDE))
        || t.u.symbol(d).flags.has(OVERRIDE)
        || t.u.is_annotated(d, UNCHECKED_OVERRIDE)
}

/// Describes how the `@targetName` of member `d` differs from that of `m`, which it overrides.
pub fn target_name_error(t: &Typer<'_>, d: SymbolId, m: SymbolId) -> String {
    let (d, m) = (t.u.symbol(d), t.u.symbol(m));
    let wanted = format!("@targetName({})", m.run_name());
    if d.run_name() == d.name {
        format!("misses a target name annotation {wanted}")
    } else if m.run_name() == m.name {
        "should not have a @targetName annotation since the overridden member hasn't one either".into()
    } else {
        format!("has a different target name annotation; it should be {wanted}")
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
