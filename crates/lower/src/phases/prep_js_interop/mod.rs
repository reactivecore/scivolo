// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The checks of `PrepJSInterop` on native JS classes, objects, traits, vals and defs and their
//! members, reported as dotty reports them, and its warnings on `Enumeration` values.

mod calling_conventions;
mod constructor_of;
mod dynamic_imports;
mod dynamic_literals;
mod enumeration_warnings;
mod explicit_classes;
mod explicit_classpath;
mod explicit_locals;
mod explicit_news;
mod explicit_objects;
mod explicit_supers;
mod explicit_type_tests;
mod export_clashes;
mod export_destinations;
mod export_infos;
mod export_nested;
mod export_overrides;
mod export_proxies;
mod export_targets;
mod exporters;
mod global_names;
mod globals;
mod imports;
mod js_classes;
mod js_names;
mod js_overrides;
mod js_trait_members;
mod load_spec_args;
mod load_specs;
mod members;
mod sam_closures;
mod tables;

pub use explicit_classes::{class_literal, transform as explicit_js_classes};
pub use export_infos::{DEFAULT_MODULE_ID, JS_EXPORT_STATIC, JS_EXPORT_TOP_LEVEL};
pub use exporters::{METHOD_EXPORT_PREFIX, PROP_EXPORT_PREFIX, add as add_exporters};
pub use global_names::{RESERVED_JS_IDENTIFIERS, is_valid_js_global_ref_name};
pub use load_spec_args::{
    LoadSpecAnnotation, LoadSpecArg, LoadSpecValue, annotations_of, load_spec_annotation,
};
pub use tables::JsTables;

use load_spec_args::annotation_span;
use load_specs::check_load_spec;

use crate::{Known, Lower, Result};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

/// The annotation of native JS types, `@js.native`, and the stub of native JS members,
/// `js.native`, a method of the same name.
const JS_NATIVE: &str = tasty::defn::JS_NATIVE;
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
/// objects, the members of native JS types not calling `js.native`, and exports; warns of the
/// `Enumeration` values that need reflection; rewrites
/// `js.constructorOf`, `js.ConstructorTag.materialize` and `js.dynamicImport` and adds the
/// exporters of members.
/// Refuses what `exporters::add` refuses, and a unit with errors, which end it as in dotty.
pub fn check(l: &mut Lower, root: TNodeId) -> Result<()> {
    let defs = l.tpd.fold(Vec::new(), root, &mut |mut out, t| {
        if let Tree::TypeDef { .. } | Tree::ValDef { .. } | Tree::DefDef { .. } = l.tpd.tree(t)
            && let Some(s) = l.tpd.sym(t)
            && (l.u.is_class(s) || !matches!(l.tpd.tree(t), Tree::TypeDef { .. }) && !l.u.is_module(s))
            && !crate::phases::getters::is_setter(l, s)
        {
            out.push((t, s));
        }
        out
    });
    for (t, s) in defs {
        let at = l.tpd.span(t);
        js_names::check_internal(l, s);
        match (l.u.is_annotated(s, JS_NATIVE), l.u.is_class(s)) {
            (false, _) => check_non_native(l, s, at),
            (true, false) => members::check_native_member(l, t, s),
            (true, true) => check_native_class(l, t, s),
        }
        js_names::check(l, s);
        if l.u.is_class(s) && is_js_type(l, s) {
            js_classes::check_class(l, t, s);
        } else if l.u.is_class(s) && in_native_js_type(l, s) && !l.u.symbol(s).is_synthetic() {
            let message = "Native JS traits, classes and objects cannot contain inner Scala traits, classes or objects (i.e., not extending js.Any)";
            l.report_error(at, message);
        }
        if l.u.is_class(s) && l.u.is_annotated(s, JS_NATIVE) && is_js_type(l, s) {
            members::check_members(l, t);
        }
    }
    dynamic_literals::check(l, root);
    sam_closures::check(l, root);
    enumeration_warnings::check(l, root);
    constructor_of::rewrite(l, root);
    let unit_owner = l.tpd.sym(root).or_else(|| l.u.package("")).expect("the unit's package");
    dynamic_imports::rewrite(l, root, unit_owner)?;
    match l.js.export_diags.take() {
        Some(diags) => exporters::report_diags(l, diags),
        None => exporters::add(l, root)?,
    }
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

/// Checks native class, object or trait `c` defined by `td`, the errors on `@js.native` and
/// the load spec annotations reported at the annotation.
fn check_native_class(l: &mut Lower, td: TNodeId, c: SymbolId) {
    let at = l.tpd.span(td);
    let native_at = annotation_span(l, c, JS_NATIVE, at);
    if l.u.is_local(c) {
        l.report_error(native_at, "@js.native is not allowed on local definitions");
    } else if !is_js_type(l, c) {
        let message =
            "Classes, traits and objects not extending js.Any may not have an @js.native annotation";
        l.report_error(native_at, message);
    } else if in_scala_class(l, c) {
        l.report_error(native_at, "Scala traits and classes may not have native JS members");
    } else if l
        .u
        .symbol(c)
        .owner
        .is_some_and(|o| l.u.is_class(o) && is_js_type(l, o) && !l.u.is_annotated(o, JS_NATIVE))
    {
        l.report_error(native_at, "non-native JS classes, traits and objects may not have native JS members");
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
}

/// Tells whether `s` is a member of a native JS type.
fn in_native_js_type(l: &mut Lower, s: SymbolId) -> bool {
    let owner = l.u.symbol(s).owner.filter(|&o| l.u.is_class(o));
    owner.is_some_and(|o| l.u.is_annotated(o, JS_NATIVE) && is_js_type(l, o))
}

/// Tells whether a Scala class or trait encloses `c` (dotty's `anyEnclosingOwner is
/// OwnerKind.ScalaClass`).
fn in_scala_class(l: &mut Lower, c: SymbolId) -> bool {
    let mut owner = l.u.symbol(c).owner;
    while let Some(o) = owner.filter(|&o| l.u.is_class(o)) {
        if !l.u.is_module_class(o) && !is_js_type(l, o) {
            return true;
        }
        owner = l.u.symbol(o).owner;
    }
    false
}

/// Tells whether class `c` extends `js.Any`.
fn is_js_type(l: &mut Lower, c: SymbolId) -> bool {
    l.u.linearization(c).iter().any(|&b| l.is_known(b, Known::JsAny))
}

/// Tells whether value `s` needs a field on Scala.js although constant (dotty's
/// `sjsNeedsField`): a member of a JS type, or exported to the top level or as static.
pub fn sjs_needs_field(l: &mut Lower, s: SymbolId) -> bool {
    let owner = l.u.symbol(s).owner;
    l.backend == crate::Backend::Js
        && (owner.is_some_and(|o| is_js_type(l, o))
            || l.u.is_annotated(s, JS_EXPORT_TOP_LEVEL)
            || l.u.is_annotated(s, JS_EXPORT_STATIC))
}
