// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The checks of `PrepJSInterop` on native JS classes, objects, traits, vals and defs and their
//! members, reported as dotty reports them.

mod constructor_of;
mod export_destinations;
mod export_infos;
mod export_proxies;
mod export_targets;
mod exporters;
mod global_names;
mod imports;
mod js_classes;
mod load_spec_args;
mod members;

pub use export_infos::{DEFAULT_MODULE_ID, JS_EXPORT_STATIC, JS_EXPORT_TOP_LEVEL};
pub use exporters::{METHOD_EXPORT_PREFIX, PROP_EXPORT_PREFIX};
pub use global_names::{RESERVED_JS_IDENTIFIERS, is_valid_js_global_ref_name};
pub use load_spec_args::{
    LoadSpecAnnotation, LoadSpecArg, LoadSpecValue, annotations_of, load_spec_annotation,
};

use load_spec_args::annotation_span;

use crate::{Known, Lower, Result};
use names::name_kinds::SETTER_SUFFIX;
use names::nme;
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

/// The annotation of native JS types, `@js.native`, a class of the package object, and the stub
/// of native JS members, `js.native`, a method of the same name.
const JS_NATIVE: &str = "scala.scalajs.js.package$.native";
const JS_GLOBAL: &str = "scala.scalajs.js.annotation.JSGlobal";
const JS_IMPORT: &str = "scala.scalajs.js.annotation.JSImport";
const JS_GLOBAL_SCOPE: &str = "scala.scalajs.js.annotation.JSGlobalScope";
const JS_NAME: &str = "scala.scalajs.js.annotation.JSName";
/// The annotations saying where JS has a native class or object, with their simple names.
const LOAD_SPECS: [(&str, &str); 3] =
    [(JS_GLOBAL, "JSGlobal"), (JS_IMPORT, "JSImport"), (JS_GLOBAL_SCOPE, "JSGlobalScope")];

/// Reports the errors of `PrepJSInterop` on the definitions of unit `root`: `@js.native` on a
/// local class or one not extending `js.Any`, the load spec annotations of native JS types, vals
/// and defs (`checkJSNativeDefinition`, `checkJSNativeLoadSpecOf`) and on other definitions
/// (`checkJSNativeSpecificAnnotsOnNonJSNative`), native vals and defs outside static Scala
/// objects, the members of native JS types not calling `js.native`, and exports; rewrites
/// `js.constructorOf` and `js.ConstructorTag.materialize` and adds the exporters of members.
/// Refuses what `exporters::add` refuses, and a unit with errors, which end it as in dotty.
pub fn check(l: &mut Lower, root: TNodeId) -> Result<()> {
    let defs = l.tpd.fold(Vec::new(), root, &mut |mut out, t| {
        if let Tree::TypeDef { .. } | Tree::ValDef { .. } | Tree::DefDef { .. } = l.tpd.tree(t)
            && let Some(s) = l.tpd.sym(t)
            && (l.u.is_class(s) || !matches!(l.tpd.tree(t), Tree::TypeDef { .. }) && !l.u.is_module(s))
        {
            out.push((t, s));
        }
        out
    });
    for (t, s) in defs.into_iter().rev() {
        let at = l.tpd.span(t);
        if l.u.is_class(s) && is_js_type(l, s) {
            js_classes::check_class(l, t, s);
        }
        match (l.u.is_annotated(s, JS_NATIVE), l.u.is_class(s)) {
            (false, _) => check_non_native(l, s, at),
            (true, false) => members::check_native_member(l, t, s),
            (true, true) => check_native_class(l, t, s),
        }
    }
    constructor_of::rewrite(l, root);
    exporters::add(l, root)?;
    match l.warnings.has_errors() {
        true => crate::unsupported(Span::NONE, "a unit with errors of PrepJSInterop"),
        false => Ok(()),
    }
}

/// Checks that non-native definition `s` at `at` has no load spec annotation, reported at the
/// annotation.
fn check_non_native(l: &mut Lower, s: SymbolId, at: Span) {
    for (annot, message) in [
        (JS_GLOBAL, "@JSGlobal can only be used on native JS definitions (with @js.native)."),
        (JS_IMPORT, "@JSImport can only be used on native JS definitions (with @js.native)."),
        (JS_GLOBAL_SCOPE, "@JSGlobalScope can only be used on native JS objects (with @js.native)."),
    ] {
        if l.u.is_annotated(s, annot) {
            let span = annotation_span(l, s, annot, at);
            l.report_error(span, message);
        }
    }
}

/// Checks native class, object or trait `c` defined by `td` and its members, the errors on
/// `@js.native` and the load spec annotations reported at the annotation.
fn check_native_class(l: &mut Lower, td: TNodeId, c: SymbolId) {
    let at = l.tpd.span(td);
    let native_at = annotation_span(l, c, JS_NATIVE, at);
    if l.u.is_local(c) {
        l.report_error(native_at, "@js.native is not allowed on local definitions");
    } else if !is_js_type(l, c) {
        let message =
            "Classes, traits and objects not extending js.Any may not have an @js.native annotation";
        l.report_error(native_at, message);
    } else if l.u.is_trait(c) {
        for (annot, name) in LOAD_SPECS {
            if l.u.is_annotated(c, annot) {
                let span = annotation_span(l, c, annot, at);
                l.report_error(span, format!("Traits may not have an @{name} annotation."));
            }
        }
    } else {
        check_load_spec(l, c, at);
    }
    members::check_members(l, td);
}

/// Tells whether class `c` extends `js.Any`.
fn is_js_type(l: &mut Lower, c: SymbolId) -> bool {
    l.u.linearization(c).iter().any(|&b| l.is_known(b, Known::JsAny))
}

/// Checks where JS has native class, object, val or def `s` defined at `at` (dotty's
/// `checkJSNativeLoadSpecOf`, `checkAndGetJSNativeLoadingSpecAnnotOf`).
fn check_load_spec(l: &mut Lower, s: SymbolId, at: Span) {
    let owner = l.u.symbol(s).owner.expect("a definition's owner");
    if l.u.is_class(owner) && l.u.is_annotated(owner, JS_NATIVE) {
        for (annot, name) in LOAD_SPECS {
            if l.u.is_annotated(s, annot) {
                l.report_error(
                    at,
                    format!("Nested JS classes and objects cannot have an @{name} annotation."),
                );
            }
        }
        return;
    }
    if l.u.is_annotated(s, JS_NAME) {
        l.report_error(at, "@JSName can only be used on members of JS types.");
    }
    let module = l.u.is_module_class(s);
    let annots: Vec<&str> =
        LOAD_SPECS.iter().filter(|(a, _)| l.u.is_annotated(s, a)).map(|(a, _)| *a).collect();
    if annots.len() != 1 {
        let message = match module {
            true => {
                "Native JS objects must have exactly one annotation among @JSGlobal, @JSImport and @JSGlobalScope."
            }
            false => {
                "Native JS classes, vals and defs must have exactly one annotation among @JSGlobal and @JSImport."
            }
        };
        l.report_error(at, message);
    }
    match annots.first().copied() {
        Some(JS_GLOBAL_SCOPE) if !module => {
            l.report_error(at, "@JSGlobalScope can only be used on native JS objects (with @js.native).");
        }
        Some(JS_GLOBAL) => check_global(l, s, at),
        Some(JS_IMPORT) => imports::check_import(l, s, at),
        _ => {}
    }
}

/// Checks the `@JSGlobal` of native definition `s`: a literal, a name for an `apply` or a setter,
/// a valid global.
fn check_global(l: &mut Lower, s: SymbolId, at: Span) {
    let class = l.u.annotations(s).iter().copied().find(|&a| l.u.full_name(a) == JS_GLOBAL);
    let given = class.and_then(|a| l.u.annotation_strings(s, a).first().cloned());
    let name = l.u.symbol(s).name.clone();
    let name = name.strip_suffix('$').unwrap_or(&name).to_owned();
    let path = match given {
        Some(Some(path)) => path,
        Some(None) => return l.report_error(at, "The argument to @JSGlobal must be a literal string."),
        None if name == nme::APPLY => {
            let message = "Native JS definitions named 'apply' must have an explicit name in @JSGlobal";
            return l.report_error(at, message);
        }
        None if name.ends_with(SETTER_SUFFIX) => {
            let message =
                "Native JS definitions with a name ending in '_=' must have an explicit name in @JSGlobal";
            return l.report_error(at, message);
        }
        None => name,
    };
    check_global_ref_path(l, &path, at);
}

/// Checks that global path `path` of a definition at `at` starts with a valid JS identifier
/// (dotty's `checkGlobalRefPath`).
fn check_global_ref_path(l: &mut Lower, path: &str, at: Span) {
    let global = path.split('.').next().unwrap_or_default();
    if !is_valid_js_global_ref_name(global) {
        let message =
            format!("The name of a JS global variable must be a valid JS identifier (got '{global}')");
        l.report_error(at, message);
    }
}
