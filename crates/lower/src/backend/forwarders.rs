// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//! The member of an object a static forwarder calls, among the members of one name and erased
//! signature, as dotty's member lookup finds it after erasure.

use crate::Lower;
use tasty::{Kind, SymbolId};

/// Tells whether member `m` has no body; a parameter of a library class has one.
pub fn is_deferred(l: &mut Lower, m: SymbolId) -> bool {
    match l.u.symbol(m).tree.is_some() {
        true => l.u.symbol(m).kind != Kind::Param && l.u.body(m).is_none(),
        false => l.u.is_deferred(m),
    }
}
