// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The checks of `@JSGlobal` and of the global paths of load specs.

use super::JS_GLOBAL;
use super::global_names::is_valid_js_global_ref_name;
use crate::Lower;
use names::name_kinds::SETTER_SUFFIX;
use names::nme;
use syntax::ast::Span;
use tasty::SymbolId;

/// Checks the `@JSGlobal` of native definition `s`: a literal, a name for an `apply` or a setter,
/// a valid global.
pub fn check_global(l: &mut Lower, s: SymbolId, at: Span) {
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
pub fn check_global_ref_path(l: &mut Lower, path: &str, at: Span) {
    let global = path.split('.').next().unwrap_or_default();
    if !is_valid_js_global_ref_name(global) {
        let message =
            format!("The name of a JS global variable must be a valid JS identifier (got '{global}')");
        l.report_error(at, message);
    }
}
