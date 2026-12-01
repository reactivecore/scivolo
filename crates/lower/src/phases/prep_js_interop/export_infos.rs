// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSExports.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The exports the annotations of a definition ask for, with dotty's errors on them (dotty's
//! `exportsOf`, `checkExportTarget`, `checkSetterSignature`).

use super::export_destinations::{Asked, check_destination, check_duplicates, report};
use super::export_targets::check_target;
use super::load_spec_args::{LoadSpecAnnotation, annotations_of};
use crate::Lower;
use names::name_kinds::SETTER_SUFFIX;
use syntax::ast::Span;
use tasty::tags::{LOCAL, PROTECTED, SYNTHETIC};
use tasty::{Kind, SymbolId};

pub const JS_EXPORT: &str = "scala.scalajs.js.annotation.JSExport";
pub const JS_EXPORT_TOP_LEVEL: &str = "scala.scalajs.js.annotation.JSExportTopLevel";
pub const JS_EXPORT_STATIC: &str = "scala.scalajs.js.annotation.JSExportStatic";
pub const JS_EXPORT_ALL: &str = "scala.scalajs.js.annotation.JSExportAll";
/// The annotations exporting the definition they annotate, in the order of [`Destination`].
const DIRECT: [&str; 3] = [JS_EXPORT, JS_EXPORT_TOP_LEVEL, JS_EXPORT_STATIC];
/// The module of a top-level export naming none (Scala.js's `DefaultModuleID`).
pub const DEFAULT_MODULE_ID: &str = "main";

/// Where a definition is exported to (dotty's `ExportDestination`).
#[derive(Clone, PartialEq, Debug)]
pub enum Destination {
    /// As a member of its class, or at the top level for a class or object.
    Normal,
    /// At the top level, of the module of this ID.
    TopLevel(String),
    /// As a static member of the companion class.
    Static,
}

/// An export of a definition (dotty's `ExportInfo`): its JS name, destination and span.
#[derive(Clone, Debug)]
pub struct ExportInfo {
    pub js_name: String,
    pub destination: Destination,
    pub span: Span,
}

/// Determines the exports of member `sym` of definition span `at`, the primary constructor of a
/// Scala class if `primary` (dotty's `exportsOf`): those of its `@JSExport`, `@JSExportTopLevel`
/// and `@JSExportStatic`, the primary constructor's on its class, and of its owner's
/// `@JSExportAll`. Reports dotty's errors on them.
pub fn exports_of(l: &mut Lower, sym: SymbolId, at: Span, primary: bool) -> Vec<ExportInfo> {
    let ctor = l.u.is_constructor(sym);
    let class = l.u.symbol(sym).owner.expect("a member's class");
    let target = if primary { class } else { sym };
    let owner = if ctor { l.u.symbol(class).owner.expect("a class's owner") } else { class };
    let direct = annotations_of(l, target, &DIRECT);
    let export_all = is_public(l, sym)
        && !l.u.symbol(sym).flags.has(SYNTHETIC)
        && !ctor
        && !l.u.is_trait(sym)
        && (!l.u.is_class(sym) || l.u.is_module_class(sym));
    let unit = match export_all {
        true => annotations_of(l, owner, &[JS_EXPORT_ALL]),
        false => Vec::new(),
    };
    let first_at = match (direct.first(), unit.first()) {
        (Some((_, a)), _) => a.span,
        (None, Some(_)) => at,
        (None, None) => return Vec::new(),
    };
    if !check_target(l, sym, first_at) {
        return Vec::new();
    }

    let mut infos: Vec<ExportInfo> = Vec::new();
    let all = direct.iter().map(|(i, a)| (Some(*i), a)).chain(unit.iter().map(|(_, a)| (None, a)));
    for (kind, annot) in all.collect::<Vec<_>>() {
        let span = match kind {
            Some(_) => annot.span,
            None => Span::new(at.point(), at.point(), at.point()),
        };
        let explicit = !annot.args.is_empty();
        let js_name = js_name(l, (sym, kind), annot, span);
        let destination = match kind {
            Some(1) => Destination::TopLevel(module_id(l, annot)),
            Some(2) => Destination::Static,
            _ => Destination::Normal,
        };
        if !matches!(destination, Destination::TopLevel(_)) && js_name.contains("__") {
            report(l, span, "An exported name may not contain a double underscore (`__`)");
        }
        let info = ExportInfo { js_name, destination, span };
        let asked = Asked { explicit, export_all: kind.is_none(), direct: &direct };
        check_destination(l, (sym, owner), &info, &asked);
        infos.push(info);
    }
    check_duplicates(l, (sym, at), &infos, !unit.is_empty());
    let mut distinct: Vec<ExportInfo> = Vec::new();
    for i in infos {
        if !distinct.iter().any(|d| d.js_name == i.js_name && d.destination == i.destination) {
            distinct.push(i);
        }
    }
    distinct
}

/// Determines the JS name of export annotation `annot` of class index `kind` among `DIRECT`
/// (`None` for `@JSExportAll`) on `sym`: its literal argument, else the default JS name of `sym`.
fn js_name(
    l: &mut Lower,
    (sym, kind): (SymbolId, Option<usize>),
    annot: &LoadSpecAnnotation,
    at: Span,
) -> String {
    if !annot.args.is_empty() {
        return match annot.string(0) {
            Some(name) => name.to_owned(),
            None => {
                let simple = kind.map_or("JSExportAll", |k| DIRECT[k].rsplit('.').next().unwrap_or_default());
                report(l, annot.args[0].span, format!("The argument to {simple} must be a literal string"));
                "dummy".to_owned()
            }
        };
    }
    let named = match l.u.is_constructor(sym) {
        true => l.u.symbol(sym).owner.expect("a constructor's class"),
        false => sym,
    };
    let name = default_js_name(l, named);
    if name.ends_with(SETTER_SUFFIX) && !is_js_setter(l, sym) {
        report(l, at, "You must set an explicit name when exporting a non-setter with a name ending in _=");
    }
    name
}

/// Determines the module ID of `@JSExportTopLevel` annotation `annot`.
fn module_id(l: &mut Lower, annot: &LoadSpecAnnotation) -> String {
    if annot.args.len() < 2 {
        return DEFAULT_MODULE_ID.to_owned();
    }
    match annot.string(1) {
        Some(id) => id.to_owned(),
        None => {
            report(l, annot.args[1].span, "moduleID must be a literal string");
            DEFAULT_MODULE_ID.to_owned()
        }
    }
}

/// Determines the JS name `sym` has by default (dotty's `defaultJSName`): a term's getter name, a
/// class's name without the `$` of an object.
pub fn default_js_name(l: &Lower, sym: SymbolId) -> String {
    let name = &l.u.symbol(sym).name;
    match l.u.is_class(sym) {
        true => name.strip_suffix('$').unwrap_or(name).to_owned(),
        false => name.strip_suffix(SETTER_SUFFIX).unwrap_or(name).to_owned(),
    }
}

/// Tells whether `sym` is public: neither private nor protected, qualified or not.
pub fn is_public(l: &mut Lower, sym: SymbolId) -> bool {
    let (private, protected) = (l.u.symbol(sym).is_private(), l.u.symbol(sym).flags.has(PROTECTED));
    !private && !protected && l.u.access_qualifier(sym).is_none()
}

/// Tells whether `sym` may be exported for its visibility: public, or protected but not
/// `protected[this]`.
pub fn has_legal_export_visibility(l: &mut Lower, sym: SymbolId) -> bool {
    let flags = l.u.symbol(sym).flags;
    is_public(l, sym) || flags.has(PROTECTED) && !flags.has(LOCAL)
}

/// Tells whether `sym` is a JS getter (dotty's `isJSGetter`): a value, or a method without
/// parameter list.
pub fn is_js_getter(l: &mut Lower, sym: SymbolId) -> bool {
    if l.u.symbol(sym).kind != Kind::Def || l.u.is_module(sym) {
        return true;
    }
    let mut info = l.u.info(sym);
    if let Some(p) = l.u.poly(info) {
        info = p.result;
    }
    l.u.method(info).is_none()
}

/// Tells whether `sym` is a JS setter (dotty's `isJSSetter`): a method named like a setter.
pub fn is_js_setter(l: &Lower, sym: SymbolId) -> bool {
    l.u.symbol(sym).kind == Kind::Def && l.u.symbol(sym).name.ends_with(SETTER_SUFFIX)
}

/// Tells whether `sym` is a JS getter or setter (dotty's `isJSProperty`).
pub fn is_js_property(l: &mut Lower, sym: SymbolId) -> bool {
    is_js_getter(l, sym) || is_js_setter(l, sym)
}
