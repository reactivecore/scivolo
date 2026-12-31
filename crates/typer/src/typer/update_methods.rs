// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! Where an `update def` of capture checking may stand (dotty's `checkWellFormed`).

use super::Typer;
use syntax::ast::NodeId;
use syntax::ast::flags as f;
use tasty::SymbolId;

/// The trait of the classes with `update` methods.
const STATEFUL: &str = "scala.caps.Stateful";

impl Typer<'_> {
    /// Reports method `sym`, defined by `tree`, if it is an `update def` outside a class extending
    /// `Stateful`, not the setter of a variable.
    pub fn check_update_method(&mut self, sym: SymbolId, tree: NodeId) {
        let flags = self.syms.flags_of(sym);
        if !flags.is(f::MUTABLE) || flags.is(f::ACCESSOR) {
            return;
        }
        let owner = self.u.symbol(sym).owner.filter(|&o| self.u.is_class(o));
        let bases = owner.map(|o| self.u.linearization(o)).unwrap_or_default();
        if bases.into_iter().any(|b| self.u.has_full_name(b, STATEFUL)) {
            return;
        }

        let name = &self.u.symbol(sym).name;
        let text =
            format!("Update method {name} must be declared in a class extending the `Stateful` trait.");
        self.error_at(self.ast.span(tree), text);
    }
}
