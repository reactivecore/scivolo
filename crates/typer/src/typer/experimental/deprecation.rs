// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/CrossVersionChecks.scala
//   compiler/src/dotty/tools/dotc/printing/PlainPrinter.scala
//! The deprecation warnings of `CrossVersionChecks`: uses of `@deprecated` definitions, deprecated
//! definitions overriding concrete ones, parents with `@deprecatedInheritance`.

use super::super::Typer;
use super::Checked;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::Span;
use syntax::diag::Category;
use tasty::tags::{CASE, ENUM, IMPLICIT, SYNTHETIC};
use tasty::{Kind, SymbolId, Universe};

const DEPRECATED: &str = "scala.deprecated";
const DEPRECATED_INHERITANCE: &str = "scala.deprecatedInheritance";
const DEPRECATED_OVERRIDING: &str = "scala.deprecatedOverriding";
/// The message dotty gives a definition of a class file with a `Deprecated` attribute.
const JAVADOC: &str = "see corresponding Javadoc for more information.";

/// The arguments of a deprecation annotation: its message and its version, empty if not given.
struct Deprecation {
    message: String,
    since: String,
}

/// Determines the deprecation of `s`: its `@deprecated` annotation, or `@Deprecated` of a class
/// file; for an object without one, that of its class.
fn deprecation(u: &mut Universe, s: SymbolId) -> Option<Deprecation> {
    if u.is_classfile_deprecated(s) {
        return Some(Deprecation { message: JAVADOC.to_owned(), since: String::new() });
    }
    if !u.is_annotated(s, DEPRECATED) {
        let class = u.is_module(s).then(|| u.module_class(s)).flatten()?;
        return u.is_annotated(class, DEPRECATED).then(|| arguments(u, class, DEPRECATED));
    }
    Some(arguments(u, s, DEPRECATED))
}

fn arguments(u: &mut Universe, s: SymbolId, annotation: &str) -> Deprecation {
    let mut args = u.annotation_literals(s, annotation).into_iter().map(Option::unwrap_or_default);
    let message = args.next().unwrap_or_default();
    Deprecation { message, since: args.next().unwrap_or_default() }
}

/// Determines the message and version of `@deprecatedOverriding` on `m`, each empty if not given.
pub fn deprecated_overriding(u: &mut Universe, m: SymbolId) -> Option<(String, String)> {
    let d = u.is_annotated(m, DEPRECATED_OVERRIDING).then(|| arguments(u, m, DEPRECATED_OVERRIDING))?;
    Some((d.message, d.since))
}

/// Warns at `span` of `text`, a deprecation of the definition of full name `origin`.
pub fn warn(t: &mut Typer, span: Span, text: String, origin: String) {
    let (start, end, point) = (span.start(), span.end(), span.point());
    t.diags.conditional_warning_at(Category::Deprecation, start, end, point, text, Some(origin));
}

/// Determines whether `s` is `@deprecated` (dotty's `isDeprecated`).
pub fn is_deprecated(u: &mut Universe, s: SymbolId) -> bool {
    deprecation(u, s).is_some()
}

/// Warns of reference `at` to `s` if `s` is deprecated, or is a synthetic method of the companion
/// of a deprecated case class, as `P(1)` calls `P.apply`; not where `skip` says (dotty's
/// `checkDeprecatedRef`).
pub fn check_deprecated_ref(t: &mut Typer, s: SymbolId, at: &Checked) {
    if !at.span.exists() {
        return;
    }
    let (annotee, d) = match deprecation(t.u, s) {
        Some(d) => (s, d),
        None => {
            let sym = t.u.symbol(s);
            if sym.kind != Kind::Def || !sym.flags.has(SYNTHETIC) {
                return;
            }
            let Some(owner) = sym.owner.filter(|&o| t.u.is_module_class(o)) else { return };
            let Some(class) = t.u.companion_class(owner).filter(|&c| t.u.symbol(c).flags.has(CASE)) else {
                return;
            };
            let Some(d) = deprecation(t.u, class) else { return };
            (class, d)
        }
    };
    if skip(t.u, s, at.owner) {
        return;
    }
    let since = if d.since.is_empty() { String::new() } else { format!(" since {}", d.since) };
    let message = if d.message.is_empty() { String::new() } else { format!(": {}", d.message) };
    let text = format!("{} is deprecated{since}{message}", located(t, annotee));
    let origin = origin(t.u, annotee);
    warn(t, at.span, text, origin);
}

/// Whether the deprecation of `s` is not reported in code owned by `owner`: an owner of the code
/// is deprecated, or for an enum case, the enum or its companion; or the code is a synthetic
/// member of a case class or its companion and `s` is that class or its member (dotty's
/// `skipDeprecation`).
pub fn skip(u: &mut Universe, s: SymbolId, owner: SymbolId) -> bool {
    let flags = u.symbol(s).flags;
    let enum_case = flags.has(ENUM) && flags.has(CASE);
    let mut at = Some(owner);
    while let Some(o) = at {
        if is_deprecated(u, o) || enum_case && is_enum_owner(u, s, o) {
            return true;
        }
        at = u.symbol(o).owner;
    }
    let (site, class) = (u.symbol(owner), u.symbol(s));
    let implicit_class_conversion = site.flags.has(IMPLICIT)
        && site.kind == Kind::Def
        && class.kind == Kind::Class
        && site.name == class.name;
    implicit_class_conversion || site.flags.has(SYNTHETIC) && is_case_class_or_member(u, s, owner)
}

/// Determines the origin dotty's `-Wconf` and `@nowarn` filters match for a deprecation of `s`:
/// its full name, without the package object of a member of one (dotty's `fullName`).
fn origin(u: &mut Universe, s: SymbolId) -> String {
    let Some(object) = u.symbol(s).owner.filter(|&o| u.is_package_object(o)) else { return u.full_name(s) };
    let name = u.symbol(s).name.to_string();
    match u.symbol(object).owner.filter(|&p| p != u.root()) {
        Some(p) => format!("{}.{name}", u.full_name(p)),
        None => name,
    }
}

/// Whether `o` is the enum that declares enum case `s` in its companion, or that companion.
fn is_enum_owner(u: &mut Universe, s: SymbolId, o: SymbolId) -> bool {
    let declaring = u.symbol(s).owner;
    let is_enum = |u: &Universe, c: SymbolId| u.is_class(c) && u.symbol(c).flags.has(ENUM);
    if is_enum(u, o) && !u.is_module_class(o) {
        return declaring.and_then(|m| u.companion_class(m)) == Some(o);
    }
    u.is_module_class(o) && u.companion_class(o).is_some_and(|c| is_enum(u, c)) && declaring == Some(o)
}

/// Whether `s` is the case class enclosing `owner` or that class's companion, or a member of one.
fn is_case_class_or_member(u: &mut Universe, s: SymbolId, owner: SymbolId) -> bool {
    let mut enclosing = owner;
    while !u.is_class(enclosing) {
        let Some(o) = u.symbol(enclosing).owner else { return false };
        enclosing = o;
    }
    let companion = match u.is_module_class(enclosing) {
        true => u.companion_class(enclosing),
        false => u.companion_module(enclosing).and_then(|m| u.module_class(m)),
    };
    let is_case = |u: &Universe, c: Option<SymbolId>| c.is_some_and(|c| u.symbol(c).flags.has(CASE));
    let is_it = |c: Option<SymbolId>| c.is_some() && (Some(s) == c || u.symbol(s).owner == c);
    (is_case(u, Some(enclosing)) || is_case(u, companion)) && (is_it(Some(enclosing)) || is_it(companion))
}

/// Warns at `span` if `s`, a definition, is deprecated and overrides concrete definitions that
/// are not (dotty's `checkDeprecatedOvers`).
pub fn check_deprecated_overs(t: &mut Typer, s: SymbolId, span: Span) {
    if !span.exists() || !is_deprecated(t.u, s) {
        return;
    }
    let overridden = t.overridden(s);
    let concrete: Vec<SymbolId> =
        overridden.into_iter().filter(|&o| !t.u.is_deferred(o) && !is_deprecated(t.u, o)).collect();
    let concrete: Vec<&str> = concrete.iter().map(|&o| t.u.symbol(o).name.as_str()).collect();
    if concrete.is_empty() {
        return;
    }
    let shown = t.syms.described(t.u, s);
    let text =
        format!("{shown} overrides concrete, non-deprecated definition(s):\n    {}", concrete.join(", "));
    t.diags.conditional_warning_at(Category::Deprecation, span.start(), span.end(), span.point(), text, None);
}

/// Warns at each parent of class template `template`, owned by `at.owner`, whose class has
/// `@deprecatedInheritance` (dotty's `checkDeprecatedInheritance`).
pub fn check_parents(t: &mut Typer, template: TNodeId, at: &Checked) {
    let T::Template { parents, .. } = *t.tpd.tree(template) else { return };
    for p in t.tpd.items(parents).to_vec() {
        let tpe = t.tpd.tpe(p);
        if let Some(class) = t.u.class_symbol(tpe) {
            let span = t.tpd.span(p);
            check_deprecated_inheritance(t, class, &Checked { span, ..*at });
        }
    }
}

fn check_deprecated_inheritance(t: &mut Typer, parent: SymbolId, at: &Checked) {
    if !at.span.exists() || !t.u.is_annotated(parent, DEPRECATED_INHERITANCE) || skip(t.u, parent, at.owner) {
        return;
    }
    let d = arguments(t.u, parent, DEPRECATED_INHERITANCE);
    let since = if d.since.is_empty() { String::new() } else { format!(" (since: {})", d.since) };
    let message = if d.message.is_empty() { String::new() } else { format!(": {}", d.message) };
    let text = format!("inheritance from {} is deprecated{since}{message}", t.syms.described(t.u, parent));
    let origin = origin(t.u, parent);
    warn(t, at.span, text, origin);
}

/// Shows `s` by its kind and name, with its owner if that is a class or a package but the empty
/// one, a package object's package for the object (dotty's `showLocated`).
pub fn located(t: &Typer, s: SymbolId) -> String {
    let shown = t.syms.described(t.u, s);
    let mut owner = t.u.symbol(s).owner;
    if let Some(o) = owner.filter(|&o| t.u.is_package_object(o)) {
        owner = t.u.symbol(o).owner;
    }
    match owner {
        Some(o) if t.u.symbol(o).kind == Kind::Package => {
            if o == t.u.root() || t.u.symbol(o).name == nme::EMPTY_PACKAGE {
                return shown;
            }
            format!("{shown} in package {}", t.u.full_name(o))
        }
        Some(o) if t.u.is_class(o) => format!("{shown} in {}", t.syms.described(t.u, o)),
        _ => shown,
    }
}
