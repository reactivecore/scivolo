// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The consistency of how JS calls a member of a JS type and the members it overrides (the
//! `OverridingPairs` check of dotty's `transformJSClassDef`).

use super::JS_NATIVE;
use super::calling_conventions::convention_name;
use crate::Lower;
use syntax::ast::Span;
use tasty::tags::{LAZY, MUTABLE, PRIVATE};
use tasty::{Kind, SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// Reports each member of JS type `c` of definition `td` that overrides a member JS calls
/// another way (`@JSName("baz") override def bar()` over `@JSName("foo") def bar()`), and, in a
/// non-native JS trait, a concrete member overriding a concrete member of a class; at the member.
pub fn check(l: &mut Lower, td: TNodeId, c: SymbolId) {
    let Some(template) = l.tpd.class_template(td) else { return };
    let site = l.u.this_type(c);
    let native = l.u.is_annotated(c, JS_NATIVE);
    for stat in l.tpd.items(template.body).to_vec() {
        if !matches!(l.tpd.tree(stat), Tree::DefDef { .. } | Tree::ValDef { .. }) {
            continue;
        }
        let Some(m) = l.tpd.sym(stat) else { continue };
        let s = l.u.symbol(m);
        if !s.kind.is_term() || s.flags.has(PRIVATE) || s.is_synthetic() || l.u.is_constructor(m) {
            continue;
        }
        let at = l.tpd.span(stat);
        for overridden in overridden(l, site, c, m, 1) {
            check_pair(l, (site, native), (m, overridden), at);
        }
    }

    let bases = l.u.linearization(c);
    let parents: Vec<SymbolId> = l.u.parents(c).into_iter().filter_map(|p| l.u.class_symbol(p)).collect();
    let at = l.tpd.span(td);
    for (i, &base) in bases.iter().enumerate().skip(1) {
        for m in l.u.decls(base).unwrap_or_default() {
            let s = l.u.symbol(m);
            if !s.kind.is_term() || s.flags.has(PRIVATE) || l.u.is_constructor(m) || l.u.is_module(m) {
                continue;
            }
            for o in overridden(l, site, c, m, i + 1) {
                let owner = l.u.symbol(o).owner.expect("a member's owner");
                if parents.iter().any(|&p| l.u.derives_from(p, base) && l.u.derives_from(p, owner)) {
                    continue;
                }
                check_pair(l, (site, native), (m, o), at);
            }
        }
    }
}

/// Reports member `m` of JS type `site`, `native` or not, at `at` if JS calls it another way
/// than `overridden`, or if it is a concrete member of a non-native JS trait overriding a
/// concrete member of a class; a concrete member counts as overriding a deferred one.
fn check_pair(
    l: &mut Lower,
    (site, native): (TypeId, bool),
    (m, overridden): (SymbolId, SymbolId),
    at: Span,
) {
    let (m, overridden) = match l.u.is_deferred(m) && !l.u.is_deferred(overridden) {
        true => (overridden, m),
        false => (m, overridden),
    };
    let (mine, other) = (convention_name(l, m), convention_name(l, overridden));
    let (Some(mine), Some(other)) = (mine, other) else { return };
    let class = l.class_of(site);
    let message = |l: &mut Lower, what: &str| {
        let theirs = shown(l, site, overridden, &other, true);
        let located = l.u.symbol(m).owner != class;
        let ours = shown(l, site, m, &mine, located);
        format!("error overriding {theirs};\n  {ours} {what}")
    };
    if mine != other {
        let text = message(l, "has a different JS calling convention");
        l.report_error(at, text);
    }
    if !native && is_js_optional(l, m) && !(l.u.is_deferred(overridden) || is_js_optional(l, overridden)) {
        let text = message(l, "cannot override a concrete member in a non-native JS trait");
        l.report_error(at, text);
    }
}

/// Lists the members of the base classes of `c` from linearization index `from` on that member
/// `m` overrides.
fn overridden(l: &mut Lower, site: TypeId, c: SymbolId, m: SymbolId, from: usize) -> Vec<SymbolId> {
    let name = l.u.symbol(m).name.clone();
    let mut out = Vec::new();
    for base in l.u.linearization(c).into_iter().skip(from) {
        for o in l.u.decls_named(base, &name) {
            let s = l.u.symbol(o);
            if s.kind.is_term() && !s.flags.has(PRIVATE) && o != m && l.u.matches(site, m, o) {
                out.push(o);
            }
        }
    }
    out
}

/// Tells whether member `m` is concrete in a non-native JS trait (dotty's `isJSOptional`).
fn is_js_optional(l: &mut Lower, m: SymbolId) -> bool {
    let owner = l.u.symbol(m).owner.expect("a member's owner");
    l.u.is_trait(owner)
        && !l.u.is_deferred(m)
        && !l.u.is_constructor(m)
        && !l.u.is_annotated(owner, JS_NATIVE)
}

/// Shows member `m` as dotty's override errors do: `method bar in class A1 of type (): Int
/// called from JS as 'method 'foo''`, its class if `located`.
fn shown(l: &mut Lower, site: TypeId, m: SymbolId, convention: &str, located: bool) -> String {
    let s = l.u.symbol(m);
    let kind = match s.kind {
        Kind::Def => "method",
        _ if s.flags.has(LAZY) => "lazy value",
        _ if s.flags.has(MUTABLE) => "variable",
        _ => "value",
    };
    let name = s.name.clone();
    let owner = s.owner.expect("a member's owner");
    let info = l.u.member_info(site, m);
    let mut info = scala_js_prefixed(&l.u.show_user(info));
    if kind == "method" && !info.starts_with(['(', '[', '=']) {
        info = format!("=> {info}");
    }
    let place = match located {
        true => {
            let owner_kind = if l.u.is_trait(owner) { "trait" } else { "class" };
            format!(" in {owner_kind} {}", l.u.symbol(owner).name)
        }
        false => String::new(),
    };
    format!("{kind} {name}{place} of type {info} called from JS as '{convention}'")
}

/// Spells the Scala.js types of `text` by their full names, `scala.scalajs.js.UndefOr`, as
/// dotty shows the classes of a Scala 2 library.
fn scala_js_prefixed(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("scalajs.") {
        let word_start =
            i == 0 || !rest[..i].ends_with(|c: char| c.is_alphanumeric() || c == '.' || c == '_');
        out.push_str(&rest[..i]);
        if word_start {
            out.push_str("scala.");
        }
        out.push_str("scalajs.");
        rest = &rest[i + "scalajs.".len()..];
    }
    out.push_str(rest);
    out
}
