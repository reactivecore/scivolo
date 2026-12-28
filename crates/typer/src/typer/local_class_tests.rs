// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymUtils.scala
//   compiler/src/dotty/tools/dotc/transform/TypeTestsCasts.scala

use super::Typer;
use tasty::{SymbolId, TypeId, Universe};

impl Typer<'_> {
    /// Determines whether a type test of a value of type `x` for class type `p` tests for a class
    /// defined in a method or block that the value's type does not see, as `case m: Marker` on an
    /// `Any` for a `class Marker` of the method: another call's `Marker` passes it too.
    pub fn is_hidden_local_test(&mut self, x: TypeId, p: TypeId) -> bool {
        let Some(class) = self.u.class_symbol(p) else { return false };
        if !term_around(self.u, Some(class)).is_some_and(|s| self.u.symbol(s).kind.is_term()) {
            return false;
        }
        let widened = self.u.widen(x);
        self.tested_classes(widened).into_iter().any(|c| is_inaccessible_child_of(self.u, class, c))
    }
}

/// Whether local class `child` is defined in another method or value than `class`, or a type
/// without one class if none (dotty's `isInaccessibleChildOf`).
fn is_inaccessible_child_of(u: &Universe, child: SymbolId, class: Option<SymbolId>) -> bool {
    term_around(u, Some(child)) != term_around(u, class)
}

/// The innermost method, value or package around class `s`.
fn term_around(u: &Universe, mut s: Option<SymbolId>) -> Option<SymbolId> {
    while let Some(class) = s.filter(|&c| u.symbol(c).kind.is_type()) {
        s = u.symbol(class).owner;
    }
    s
}
