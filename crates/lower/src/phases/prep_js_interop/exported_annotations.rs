// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala

use super::JS_NATIVE;
use crate::Lower;
use tasty::SymbolId;
use tasty::tags::EXPORTED;

/// The package of the Scala.js annotations an export forwarder loses.
const JS_ANNOTATION_PACKAGE: &str = "scala.scalajs.js.annotation";

/// Removes `@js.native` and the annotations of `scala.scalajs.js.annotation` from export
/// forwarder `s`, from those recorded and those this run typed; its TASTy keeps them (dotty's
/// `stripJSAnnotsOnExported`).
pub fn strip(l: &mut Lower, s: SymbolId) {
    if !l.u.symbol(s).flags.has(EXPORTED) {
        return;
    }

    for class in l.u.annotations(s).to_vec() {
        if is_js_annotation(l, class) {
            l.u.remove_annotation(s, class);
        }
    }

    for annot in l.tpd.annotations(s).to_vec() {
        if l.u.class_symbol(l.tpd.tpe(annot)).is_some_and(|c| is_js_annotation(l, c)) {
            l.tpd.remove_annotation(s, annot);
        }
    }
}

/// Tells whether annotation class `class` is `@js.native` or of `scala.scalajs.js.annotation`.
fn is_js_annotation(l: &mut Lower, class: SymbolId) -> bool {
    let package = l.u.package(JS_ANNOTATION_PACKAGE);
    l.u.full_name(class) == JS_NATIVE || package.is_some() && l.u.symbol(class).owner == package
}
