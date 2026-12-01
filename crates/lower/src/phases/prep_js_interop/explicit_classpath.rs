// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/ExplicitJSClasses.scala
//! The `$jsname` fields of the classes of the class path (dotty's `ExplicitJSClasses.transformInfo`).

use super::explicit_classes::JS_CLASS_FIELD_SUFFIX;
use super::is_js_type;
use crate::Lower;
use crate::definitions::symbol;
use tasty::tags::{ARTIFACT, SYNTHETIC};
use tasty::{Flags, Kind, SymbolId};

/// Finds the field `C$jsname` of class `owner` holding the JS class value of its inner JS class
/// `class`; of a class of the class path, defines it as dotty's `transformInfo` gives it to every
/// class: `new o.Inner` and `extends o.Inner` for `class Outer { class Inner extends js.Object }`
/// of a library.
pub fn js_class_field(l: &mut Lower, owner: SymbolId, class: SymbolId) -> Option<SymbolId> {
    let name = format!("{}{JS_CLASS_FIELD_SUFFIX}", l.u.symbol(class).name);
    if let Some(&field) = l.u.decls_named(owner, name.as_str()).first() {
        return Some(field);
    }
    if l.u.symbol(owner).tree.is_none() || l.u.is_java_defined(owner) {
        return None;
    }
    let flags = Flags::default().with(SYNTHETIC).with(ARTIFACT);
    let field = l.u.define(symbol(&name, Kind::Val, owner, flags));
    if is_js_type(l, owner) {
        l.js_class_fields.insert(field, class);
    }
    let any_ref = l.u.class_ref(tasty::defn::OBJECT);
    l.u.set_info(field, any_ref);
    Some(field)
}
