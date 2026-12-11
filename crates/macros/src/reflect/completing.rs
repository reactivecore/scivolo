//! The refusal of a macro reading a value or method whose inferred type is being typed, which
//! dotty completes there: a cyclic reference (`Recursive value a needs type`).

use super::{Fallible, Refusal};
use crate::host::Host;
use tasty::{SymbolId, Type, TypeId};

/// The refusal of a macro reading a definition whose inferred type is being typed, thrown as
/// dotty's `CyclicReference` (`vm::CYCLIC`): it refuses the expansion only when the macro reads
/// the exception's message or does not catch it.
pub const COMPLETING: Refusal =
    Refusal::gap("a macro reading the type or members of a definition whose type is inferred");

impl Host {
    /// Refuses `s` if it is a value or method whose inferred type is being typed: dotty's
    /// `Symbol.flags`, `info`, `annotations`, `tree`, `paramSymss`, its declarations, members and
    /// children, and `ValDef(s, _)`, `DefDef(s, _)` and `s.overridingSymbol(c)` complete it.
    pub fn completed(&self, s: SymbolId) -> Fallible<()> {
        match self.typer.completing.contains(&s) {
            true => Err(COMPLETING),
            false => Ok(()),
        }
    }

    /// Refuses `t` if a part of it is a reference to a value or method whose inferred type is
    /// being typed, which dotty widens there (`widen`, `<:<`, `=:=`, `typeSymbol`, `baseClasses`).
    pub fn completed_in(&mut self, t: TypeId) -> Fallible<()> {
        if self.typer.completing.is_empty() {
            return Ok(());
        }
        let completing = &self.typer.completing;
        let refers = self.u.any_part_mut(t, &mut |u, part| {
            let s = match *u.ty(part) {
                Type::Sym(_, s) => Some(s),
                Type::TermRef(..) => u.resolve_ref(part),
                _ => None,
            };
            s.is_some_and(|s| completing.contains(&s))
        });
        match refers {
            true => Err(COMPLETING),
            false => Ok(()),
        }
    }
}
