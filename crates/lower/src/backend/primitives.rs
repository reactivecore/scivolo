// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/ScalaPrimitives.scala

use crate::Lower;
use names::nme;
use tasty::{Erased, SymbolId};

/// What a call of a method dotty's `ScalaPrimitives` generates inline does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prim {
    /// An arithmetic, bit, comparison or logical operation of a primitive value class, by the
    /// method's name: `1 + 2`, `a < b`, `-x`, `p && q`.
    Operation,
    /// `toByte`, `toShort`, `toChar`, `toInt`, `toLong`, `toFloat` or `toDouble` of a primitive
    /// value class.
    Coercion,
    /// `+` of `String`, or of a primitive value class taking a `String`: `"a" + x`, `1 + "a"`.
    Concat,
    /// `eq`, `ne`, `==` or `!=` of `Any` or `Object`.
    Equality,
    /// `##` of `Any` or `Object`.
    Hash,
    /// `Object.synchronized`.
    Synchronized,
    /// `Int.box(i)` and the other primitive objects' `box`.
    Box,
    /// `Int.unbox(o)` and the other primitive objects' `unbox`.
    Unbox,
}

/// The conversion methods of the primitive value classes.
pub const COERCIONS: [&str; 7] =
    [nme::TO_BYTE, nme::TO_SHORT, nme::TO_CHAR, nme::TO_INT, nme::TO_LONG, nme::TO_FLOAT, nme::TO_DOUBLE];

/// Classifies method `m` if dotty's `ScalaPrimitives` lists it (`init`): the methods of the eight
/// primitive value classes (not `Unit`'s), string concatenation, universal equality, `##`,
/// `synchronized`, and the primitive objects' `box` and `unbox`. Array operations, `throw` and
/// the platforms' own primitives are each backend's.
pub fn scala_primitive(l: &mut Lower, m: SymbolId) -> Option<Prim> {
    if l.is_box(m) {
        return Some(Prim::Box);
    }
    if l.unboxed_by(m).is_some() {
        return Some(Prim::Unbox);
    }

    let owner = l.u.symbol(m).owner?;
    let name = l.u.symbol(m).name.clone();
    let defn = l.u.defn();
    let value_class = l.primitive_of_class(owner).is_some();
    if name == nme::ADD && (owner == defn.string || value_class && takes_string(l, m)) {
        return Some(Prim::Concat);
    }
    if value_class {
        return Some(match COERCIONS.contains(&name.as_str()) {
            true => Prim::Coercion,
            false => Prim::Operation,
        });
    }

    if ![defn.any, defn.any_ref, defn.object].contains(&owner) {
        return None;
    }
    match name.as_str() {
        nme::EQ | nme::NE | nme::REF_EQ | nme::REF_NE => Some(Prim::Equality),
        nme::HASHHASH => Some(Prim::Hash),
        nme::SYNCHRONIZED => Some(Prim::Synchronized),
        _ => None,
    }
}

/// Whether method `m`'s first parameter erases to `String`.
fn takes_string(l: &mut Lower, m: SymbolId) -> bool {
    let string = Erased::Class(tasty::defn::STRING.into());
    l.u.erased_method(m).0.first() == Some(&string)
}
