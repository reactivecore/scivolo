// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSExports.scala
//   compiler/src/dotty/tools/dotc/reporting/UniqueMessagePositions.scala
//! dotty's errors on where a definition is exported to (the destination checks of `exportsOf`).

use super::export_infos::JS_EXPORT_STATIC;
use super::export_infos::{Destination, ExportInfo, is_js_getter, is_js_property};
use super::export_targets::param_flags;
use super::global_names::is_js_identifier_name;
use super::load_spec_args::{LoadSpecAnnotation, annotations_of};
use super::{JS_NATIVE, is_js_type};
use crate::Lower;
use names::name_kinds::SETTER_SUFFIX;
use names::nme;
use syntax::ast::Span;
use tasty::tags::{LAZY, MUTABLE};
use tasty::{Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

const TOP_LEVEL_JS_EXPORT: &str =
    "@JSExport is forbidden on top-level definitions. Use @JSExportTopLevel instead.";
const TO_STRING: &str =
    "You may not export a zero-argument method named other than 'toString' under the name 'toString'";
const APPLY: &str = "A member cannot be exported to function application. Add @JSExport(\"apply\") to export under the name apply.";
const STATIC_OWNER: &str =
    "Only a static object whose companion class is a non-native JS class may export its members as static.";
const STATIC_APPLY: &str = "A member cannot be exported to function application as static. Use @JSExportStatic(\"apply\") to export it under the name 'apply'.";
const STATIC_ORDER: &str = "@JSExportStatic vals and vars must be defined before any other val/var, and before any constructor statement.";
const STATIC_TWICE: &str = "Fields (val or var) cannot be exported as static more than once";
const STATIC_AND_TOP_LEVEL: &str =
    "Fields (val or var) cannot be exported both as static and at the top-level";

/// How an export is asked for: whether its annotation names it, whether it is `@JSExportAll`'s,
/// and the export annotations on its definition.
pub struct Asked<'a> {
    pub explicit: bool,
    pub export_all: bool,
    pub direct: &'a [(usize, LoadSpecAnnotation)],
}

/// Checks export `info` of `sym` in `owner` (the class of a constructor's class) for its
/// destination.
pub fn check_destination(
    l: &mut Lower,
    (sym, owner): (SymbolId, SymbolId),
    info: &ExportInfo,
    asked: &Asked,
) {
    let Asked { explicit, export_all, direct } = *asked;
    let at = info.span;
    let apply = l.u.symbol(sym).name == nme::APPLY;
    match &info.destination {
        Destination::Normal => {
            if l.u.symbol(owner).kind == Kind::Package || l.u.is_package_object(owner) {
                report(l, at, TOP_LEVEL_JS_EXPORT);
            }
            let no_params = param_flags(l, sym).is_empty();
            let named = l.u.symbol(sym).name == "toString";
            if info.js_name == "toString" && !named && no_params && !is_js_getter(l, sym) {
                report(l, at, TO_STRING);
            }
            let tolerated =
                export_all && direct.iter().any(|(k, a)| *k == 0 && a.string(0) == Some(nme::APPLY));
            if !explicit && apply && !tolerated {
                report(l, at, APPLY);
            }
        }
        Destination::TopLevel(_) => {
            if l.u.symbol(sym).flags.has(LAZY) {
                report(l, at, "You may not export a lazy val to the top level");
            } else if l.u.symbol(sym).kind == Kind::Def && is_js_property(l, sym) && !is_var_setter(l, sym) {
                report(l, at, "You may not export a getter or a setter to the top level");
            }
            if !l.u.is_static_owner(owner) {
                report(l, at, "Only static objects may export their members to the top level");
            }
            if !is_js_identifier_name(&info.js_name) {
                report(l, at, "The top-level export name must be a valid JavaScript identifier name");
            }
        }
        Destination::Static => {
            let companion = l.u.companion_class(owner);
            let js_companion = companion
                .is_some_and(|c| !l.u.is_trait(c) && is_js_type(l, c) && !l.u.is_annotated(c, JS_NATIVE));
            if !l.u.is_static_module(owner) || !js_companion {
                report(l, at, STATIC_OWNER);
            }
            if l.u.symbol(sym).flags.has(LAZY) {
                report(l, at, "You may not export a lazy val as static");
            }
            if !explicit && apply {
                report(l, at, STATIC_APPLY);
            }
            if l.u.is_class(sym) || l.u.is_constructor(sym) {
                report(l, at, "Implementation restriction: cannot export a class or object as static");
            }
        }
    }
}

/// Warns of a JS name `sym` defined at `at` is exported under twice as a member, `export_all` if
/// its owner has `@JSExportAll`; reports a field exported as static twice or also at the top
/// level.
pub fn check_duplicates(l: &mut Lower, (sym, at): (SymbolId, Span), infos: &[ExportInfo], export_all: bool) {
    let mut seen: Vec<(&str, usize)> = Vec::new();
    for i in infos.iter().filter(|i| i.destination == Destination::Normal) {
        match seen.iter_mut().find(|(n, _)| *n == i.js_name) {
            Some((_, count)) => *count += 1,
            None => seen.push((&i.js_name, 1)),
        }
    }
    for (name, count) in seen {
        let duplicate = match name == nme::APPLY && count == 2 {
            true => !export_all,
            false => count > 1,
        };
        if duplicate {
            l.warnings.warning_at(at.start(), at.end(), at.point(), "Found duplicate @JSExport");
        }
    }
    if l.u.symbol(sym).kind == Kind::Def {
        return;
    }
    let Some(first) = infos.iter().rposition(|i| i.destination == Destination::Static) else { return };
    for (k, i) in infos.iter().enumerate() {
        match i.destination {
            Destination::Static if k != first => report(l, i.span, STATIC_TWICE),
            Destination::TopLevel(_) => report(l, i.span, STATIC_AND_TOP_LEVEL),
            _ => {}
        }
    }
}

/// Reports the `@JSExportStatic` fields among the statements `stats` of an object after another
/// field or a statement (dotty's check of `transformTemplate`).
pub fn check_static_fields_first(l: &mut Lower, stats: &[TNodeId]) {
    let mut seen = false;
    for &stat in stats {
        match l.tpd.tree(stat) {
            Tree::ValDef { .. } => {
                let Some(f) = l.tpd.sym(stat) else { continue };
                if !annotations_of(l, f, &[JS_EXPORT_STATIC]).is_empty() {
                    if seen {
                        report(l, l.tpd.span(stat), STATIC_ORDER);
                    }
                } else if !l.u.symbol(f).flags.has(LAZY) && !l.u.is_module(f) {
                    seen = true;
                }
            }
            Tree::DefDef { .. } | Tree::TypeDef { .. } => {}
            _ => seen = true,
        }
    }
}

/// Reports error `message` at `at` unless an error overlapping it was reported, as dotty's
/// reporter shows one error per position (`UniqueMessagePositions`).
pub fn report(l: &mut Lower, at: Span, message: impl Into<String>) {
    let error = |d: &&syntax::diag::Diagnostic| d.level == syntax::diag::Level::Error;
    let hidden = l.warnings.items.iter().filter(error).any(|d| d.start <= at.end() && at.start() <= d.end);
    if !hidden || !at.exists() {
        l.report_error(at, message.into());
    }
}

/// Tells whether method `m` is the setter of a `var` of its class.
fn is_var_setter(l: &Lower, m: SymbolId) -> bool {
    let Some(getter) = l.u.symbol(m).name.strip_suffix(SETTER_SUFFIX) else { return false };
    let owner = l.u.symbol(m).owner.expect("a member's class");
    let vars = l.u.symbol(owner).decls.iter().map(|&d| l.u.symbol(d));
    vars.into_iter().any(|d| d.kind == Kind::Val && d.name == getter && d.flags.has(MUTABLE))
}
