// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The checks of where JS has a native class, object, val or def.

use super::load_spec_args::annotations_of;
use super::{JS_NAME, JS_NATIVE, LOAD_SPECS, globals, imports};
use crate::Lower;
use syntax::ast::Span;
use tasty::SymbolId;

/// Checks where JS has native class, object, val or def `s` defined at `at` (dotty's
/// `checkJSNativeLoadSpecOf`, `checkAndGetJSNativeLoadingSpecAnnotOf`): the errors on an
/// annotation reported there, a missing one at `at`.
pub fn check_load_spec(l: &mut Lower, s: SymbolId, at: Span) {
    let annots = annotations_of(l, s, &LOAD_SPECS.map(|(a, _)| a));
    let owner = l.u.symbol(s).owner.expect("a definition's owner");
    if l.u.is_class(owner) && l.u.is_annotated(owner, JS_NATIVE) {
        for (i, annot) in &annots {
            let name = LOAD_SPECS[*i].1;
            l.report_error(
                annot.span,
                format!("Nested JS classes and objects cannot have an @{name} annotation."),
            );
        }
        if l.u.is_static_owner(owner) {
            for (_, name) in annotations_of(l, s, &[JS_NAME]) {
                if name.args.first().is_some_and(|a| !a.is_string) {
                    let message = "Implementation restriction: @JSName with a js.Symbol is not supported on nested native classes and objects";
                    l.report_error(name.span, message);
                }
            }
        }
        return;
    }

    let module = l.u.is_module_class(s);
    let message = match module {
        true => {
            "Native JS objects must have exactly one annotation among @JSGlobal, @JSImport and @JSGlobalScope."
        }
        false => {
            "Native JS classes, vals and defs must have exactly one annotation among @JSGlobal and @JSImport."
        }
    };
    match annots.split_first() {
        None => l.report_error(at, message),
        Some((_, duplicates)) => {
            for (_, annot) in duplicates {
                l.report_error(annot.span, message);
            }
        }
    }

    match annots.first() {
        Some((2, annot)) if !module => {
            l.report_error(
                annot.span,
                "@JSGlobalScope can only be used on native JS objects (with @js.native).",
            );
        }
        Some((0, _)) => globals::check_global(l, s, at),
        Some((1, _)) => imports::check_import(l, s, at),
        _ => {}
    }
}
