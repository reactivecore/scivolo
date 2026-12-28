// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Which calls that fail are tried again on their qualifier converted.

use super::super::super::Typer;
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// Tells whether a call of one of `syms`, members of `prefix`, to the arguments of `proto` is
    /// tried again on its qualifier converted, or as an extension call, once it fails: not that of a
    /// lone member with a `using` clause before the arguments, as `x.twice(_ + 1)` for
    /// `def twice(using M: Monad[F])(p: A => Int)`. Its function is then `x.twice(using m)`, no
    /// selection (dotty's `tryInsertImplicitOnQualifier` after `adaptToArgs`). An `implicit` clause
    /// takes the arguments itself.
    pub fn is_call_retried(&mut self, (prefix, syms): (TypeId, &[SymbolId]), proto: usize) -> bool {
        let &[s] = syms else { return true };
        if self.protos[proto].using {
            return true;
        }
        let tpe = self.ref_type(Some(prefix), s);
        let Some(info) = self.method_info(tpe) else { return true };
        let info = self.u.strip_poly(info);
        !self.u.method(info).is_some_and(|m| m.contextual)
    }
}
