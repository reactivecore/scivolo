// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The checks of the `@JSImport` of a native JS class, object, val or def.

use super::JS_IMPORT;
use super::globals::check_global_ref_path;
use super::load_spec_args::{LoadSpecValue, load_spec_annotation};
use crate::Lower;
use names::name_kinds::SETTER_SUFFIX;
use names::nme;
use syntax::ast::Span;
use tasty::SymbolId;

/// Checks the `@JSImport` of native definition `s` at `at` (dotty's `checkJSImportLiteral` and
/// its `checkJSNativeLoadSpecOf` case): literal arguments, a name for an `apply` or a setter, a
/// valid global fallback.
pub fn check_import(l: &mut Lower, s: SymbolId, at: Span) {
    let Some(annot) = load_spec_annotation(l, s, JS_IMPORT) else { return };
    let mut errors = Vec::new();
    for (i, arg) in annot.args.iter().enumerate() {
        let message = match (i, &arg.value) {
            (_, LoadSpecValue::String(_)) | (1, LoadSpecValue::Namespace) => continue,
            (0, _) => "The first argument to @JSImport must be a literal string.",
            (1, _) => {
                "The second argument to @JSImport must be literal string or the JSImport.Namespace object."
            }
            _ => "The third argument to @JSImport, when present, must be a literal string.",
        };
        errors.push((arg.span, message));
    }
    errors.into_iter().for_each(|(span, message)| l.report_error(span, message));

    if annot.args.len() < 2 {
        let name = l.u.symbol(s).name.clone();
        let name = name.strip_suffix('$').unwrap_or(&name);
        if name == nme::APPLY {
            let message = "Native JS definitions named 'apply' must have an explicit name in @JSImport";
            l.report_error(annot.span, message);
        } else if name.ends_with(SETTER_SUFFIX) {
            let message =
                "Native JS definitions with a name ending in '_=' must have an explicit name in @JSImport";
            l.report_error(annot.span, message);
        }
    }

    if let Some(fallback) = annot.string(2) {
        check_global_ref_path(l, fallback, at);
    }
}
