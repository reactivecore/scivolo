// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala

use crate::typer::Typer;
use tasty::tags::{PRIVATE, TRACKED};
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Tells whether class member `sym` is `tracked` or overrides a `tracked` member of a base
    /// class (the `isTracked` of dotty's `Namer.inferredResultType`).
    pub fn is_tracked_member(&mut self, sym: SymbolId) -> bool {
        if self.u.symbol(sym).flags.has(TRACKED) {
            return true;
        }
        let Some(cls) = self.u.symbol(sym).owner.filter(|&o| self.u.symbol(o).kind == Kind::Class) else {
            return false;
        };
        let name = self.u.symbol(sym).name.clone();
        let bases = self.u.linearization(cls).into_iter().skip(1);
        bases.flat_map(|b| self.u.symbol(b).decls.clone()).any(|m| {
            let s = self.u.symbol(m);
            let tracked = s.flags.has(TRACKED) && !s.flags.has(PRIVATE);
            s.name == name && s.kind.is_term() && s.kind != Kind::Param && tracked
        })
    }
}
