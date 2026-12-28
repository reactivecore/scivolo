//! The refusal of a macro reading a value or method whose inferred type is being typed, which
//! dotty completes there: a cyclic reference (`Recursive value a needs type`); other definitions
//! still to be typed are completed (`on_demand`).

use super::{Fallible, Refusal};
use crate::host::Host;
use tasty::{SymbolId, Type, TypeId, Universe};

/// The refusal of a macro reading a definition whose inferred type is being typed, thrown as
/// dotty's `CyclicReference` (`vm::CYCLIC`): it refuses the expansion only when the macro reads
/// the exception's message or does not catch it.
pub const COMPLETING: Refusal =
    Refusal::gap("a macro reading the type or members of a definition whose type is inferred");

/// The refusal of a macro reading a type with a part referring to a definition whose inferred
/// type is being typed, or comparing such a type, which dotty may answer without completing it
/// (`List[a.type].typeSymbol`, `a.type <:< a.type`): thrown as `Unsupported`, never caught.
const COMPLETING_PART: Refusal = Refusal::gap(
    "a macro reading the type or members of a definition whose type is inferred, by a type it is part of",
);

impl Host {
    /// Has the typer complete `s` as `known` does; refuses `s` if it is a value or method whose
    /// inferred type is being typed: dotty's `Symbol.flags`, `info`, `annotations`, `tree`,
    /// `paramSymss`, `signature`, its declarations, members and children, and `ValDef(s, _)`,
    /// `DefDef(s, _)` and `s.overridingSymbol(c)` complete it.
    pub fn completed(&mut self, s: SymbolId) -> Fallible<()> {
        match self.typer.completing.contains(&s) {
            true => Err(COMPLETING),
            false => self.known(s),
        }
    }

    /// Completes the parts of `t` as `completed_parts` does; refuses `t` if it is a reference to a
    /// value or method whose inferred type is being typed, which dotty widens there (`widen`,
    /// `typeSymbol`, `baseClasses`), as `completed` does.
    pub fn completed_in(&mut self, t: TypeId) -> Fallible<()> {
        match refers(&mut self.u, &self.typer.completing, t) {
            true => Err(COMPLETING),
            false => self.completed_parts(t),
        }
    }

    /// Has the typer complete the definitions `t` refers to as `known_parts` does; refuses `t` if
    /// a part of it is a reference to a value or method whose inferred type is being typed, never
    /// as the `CyclicReference` a macro may catch: for a comparison (`<:<`, `=:=`) and a part
    /// other than `t`, dotty may answer without completing it.
    pub fn completed_parts(&mut self, t: TypeId) -> Fallible<()> {
        let completing = &self.typer.completing;
        match !completing.is_empty() && self.u.any_part_mut(t, &mut |u, part| refers(u, completing, part)) {
            true => Err(COMPLETING_PART),
            false => self.known_parts(t),
        }
    }
}

/// Determines whether `t` is a reference to one of the definitions `completing`.
fn refers(u: &mut Universe, completing: &[SymbolId], t: TypeId) -> bool {
    if completing.is_empty() {
        return false;
    }
    let s = match *u.ty(t) {
        Type::Sym(_, s) => Some(s),
        Type::TermRef(..) => u.resolve_ref(t),
        _ => None,
    };
    s.is_some_and(|s| completing.contains(&s))
}
