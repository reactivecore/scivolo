// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! Class members whose inferred type keeps the right-hand side's: the tracked ones and those that
//! override a tracked member (`isTracked` of dotty's `inferredResultType`).

use crate::typer::Typer;
use syntax::ast::flags as f;
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Determines whether class member `sym` is tracked or overrides a tracked member, as `a` in
    /// `new F { val a = 1 }` for `trait F { tracked val a: Int }`.
    pub fn is_tracked_member(&mut self, sym: SymbolId) -> bool {
        if self.is_tracked(sym) {
            return true;
        }
        let Some(cls) = self.u.symbol(sym).owner.filter(|&o| self.u.symbol(o).kind == Kind::Class) else {
            return false;
        };
        let name = self.u.symbol(sym).name.clone();
        let bases: Vec<SymbolId> = self.u.linearization(cls).into_iter().skip(1).collect();
        bases.into_iter().any(|base| {
            let members = self.u.symbol(base).decls.clone();
            members.into_iter().any(|m| {
                let s = self.u.symbol(m);
                s.name == name && s.kind.is_term() && !s.flags.has(tasty::tags::PRIVATE) && self.is_tracked(m)
            })
        })
    }

    /// Whether `sym` carries the `tracked` modifier.
    fn is_tracked(&self, sym: SymbolId) -> bool {
        self.syms.flags.get(&sym).is_some_and(|fl| fl.is(f::TRACKED))
            || self.u.symbol(sym).flags.has(tasty::tags::TRACKED)
    }
}
