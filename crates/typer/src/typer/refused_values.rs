// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! Packages and Java classes used as values (dotty's `checkValue`).

use super::{Refusal, Typer};
use crate::tpd::TNodeId;
use syntax::ast::NodeId;
use tasty::{Kind, SymbolId};

/// The refusal of a package or a Java class's object used as a value.
pub const NOT_A_VALUE: Refusal = Refusal::dotty_error("package or object of a Java class used as a value");

impl Typer<'_> {
    /// Reports `what`, the refusal of tree `id` for symbol `sym`: of a package or a Java class's object
    /// used as a value as dotty's `SymbolIsNotAValue` (E119), else as it is.
    pub fn refused_value(&mut self, id: NodeId, sym: SymbolId, what: Refusal) -> TNodeId {
        if what != NOT_A_VALUE {
            return self.unsupported(id, what);
        }
        let shown = match self.u.symbol(sym).kind {
            Kind::Package => format!("package {}", self.u.full_name(sym)),
            _ => format!("Java defined class {}", self.u.symbol(sym).name),
        };
        self.error(id, super::errors::not_a_value(&shown))
    }
}
