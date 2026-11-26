// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The checks of `@JSGlobal` and of the global paths of load specs.

use super::JS_GLOBAL;
use super::global_names::is_valid_js_global_ref_name;
use super::load_spec_args::load_spec_annotation;
use crate::Lower;
use names::name_kinds::SETTER_SUFFIX;
use names::nme;
use syntax::ast::Span;
use tasty::SymbolId;

/// Checks the `@JSGlobal` of native definition `s` at `at` (dotty's `checkJSGlobalLiteral` and
/// the `@JSGlobal` case of `checkJSNativeLoadSpecOf`): a literal, reported at the argument; a
/// name for an `apply` or a setter, reported at the annotation; a valid global, at `at`.
pub fn check_global(l: &mut Lower, s: SymbolId, at: Span) {
    let Some(annot) = load_spec_annotation(l, s, JS_GLOBAL) else { return };
    if let Some(arg) = annot.args.first().filter(|_| annot.string(0).is_none()) {
        l.report_error(arg.span, "The argument to @JSGlobal must be a literal string.");
    }
    let name = l.u.symbol(s).name.clone();
    let name = name.strip_suffix('$').unwrap_or(&name).to_owned();
    let path = match annot.string(0) {
        Some(path) => path.to_owned(),
        None if name == nme::APPLY => {
            let message = "Native JS definitions named 'apply' must have an explicit name in @JSGlobal";
            l.report_error(annot.span, message);
            name
        }
        None if name.ends_with(SETTER_SUFFIX) => {
            let message =
                "Native JS definitions with a name ending in '_=' must have an explicit name in @JSGlobal";
            l.report_error(annot.span, message);
            name.strip_suffix(SETTER_SUFFIX).unwrap_or(&name).to_owned()
        }
        None => name,
    };
    check_global_ref_path(l, &path, at);
}

/// Checks that global path `path` of a definition at `at` starts with a valid JS identifier
/// (dotty's `checkGlobalRefPath`).
pub fn check_global_ref_path(l: &mut Lower, path: &str, at: Span) {
    let global = path.split('.').next().unwrap_or_default();
    if !is_valid_js_global_ref_name(global) {
        let message =
            format!("The name of a JS global variable must be a valid JS identifier (got '{global}')");
        l.report_error(at, message);
    }
}
