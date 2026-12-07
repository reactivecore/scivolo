// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala

use crate::Lower;
use crate::phases::casts::type_of;
use tasty::TypeId;

/// Erases the type of class literal `classOf[tpe]` (dotty's `clsOf` after erasure): a type
/// erasing to `tpe`'s erasure, `BoxedUnit` for an alias or opaque type of `Unit`; `Unit` itself
/// stays, as the class of the primitive `Unit`. An opaque type `O = String` gives `String`.
pub fn erased_class_literal(l: &mut Lower, tpe: TypeId) -> TypeId {
    if l.u.referenced(tpe) == Some(l.u.defn().unit) {
        return tpe;
    }
    let erased = l.u.erase_boxed(tpe).boxing_unit();
    type_of(l, &erased)
}
