// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! The GADT bounds undone for a definition typed ahead outside the cases and method bodies that
//! set them.

use super::Typer;
use super::gadt_cases::{Gadt, OpenScope};
use crate::ctx::{LevelId, Levels};
use tasty::{GadtConstraint, Universe};

/// The GADT constraint before the bounds of cases were undone for a definition typed ahead, which
/// is restored after it with its log, so that the marks taken before stay valid.
pub struct Suspended {
    whole: Option<GadtConstraint>,
    /// Whether bounds in force were undone.
    undone: bool,
    hidden: Vec<GadtConstraint>,
    /// The scopes that do not enclose the definition.
    open: Vec<OpenScope>,
    cases: u32,
}

impl Typer<'_> {
    /// Runs `f` as the typing ahead of a definition at `level`: without the bounds of the cases
    /// that do not enclose it, and narrowing nothing outside a case of its own (dotty's completer
    /// context).
    pub fn outside_gadt_cases<R>(&mut self, level: LevelId, f: impl FnOnce(&mut Self) -> R) -> R {
        let suspended = self.gadt.suspend(self.u, &self.levels, level);
        let result = f(self);
        self.gadt.resume(self.u, suspended);
        result
    }
}

impl Gadt {
    /// Undoes, for a definition typed ahead at `level`, the bounds of the cases and method bodies
    /// that do not enclose it.
    pub fn suspend(&mut self, u: &mut Universe, levels: &Levels, level: LevelId) -> Suspended {
        let hidden = std::mem::take(&mut self.hidden);
        let first = self.open.iter().position(|o| !encloses(levels, o.level, level));
        let open = first.map(|i| self.open.split_off(i)).unwrap_or_default();
        let known = hidden.first().unwrap_or(u.gadt());
        let mark = open.first().map_or(known.mark(), |o| o.mark);
        let undone = known.mark().0 > mark.0;
        let whole = (undone || !hidden.is_empty()).then(|| match hidden.first().cloned() {
            Some(known) => std::mem::replace(u.gadt_mut(), known),
            None => u.gadt().clone(),
        });
        u.gadt_mut().rollback(mark);
        self.suspended += usize::from(undone);
        Suspended { whole, undone, hidden, open, cases: std::mem::replace(&mut self.cases, 0) }
    }

    /// Restores the bounds `suspend` undid.
    pub fn resume(&mut self, u: &mut Universe, suspended: Suspended) {
        self.cases = suspended.cases;
        self.hidden = suspended.hidden;
        self.open.extend(suspended.open);
        self.suspended -= usize::from(suspended.undone);
        if let Some(whole) = suspended.whole {
            *u.gadt_mut() = whole;
        }
    }
}

/// Tells whether scope level `case` is `level` or encloses it.
fn encloses(levels: &Levels, case: LevelId, level: LevelId) -> bool {
    let mut l = Some(level);
    while let Some(i) = l {
        if i == case {
            return true;
        }
        l = levels.outer(i);
    }
    false
}
