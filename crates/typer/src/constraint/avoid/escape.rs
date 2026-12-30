//! Local symbols a variable's bound cannot do without.

use super::super::{At, Constraint};
use syntax::ast::Span;
use tasty::{SymbolId, TypeId, Universe};

/// A local symbol that a variable's bound cannot do without.
#[derive(Clone, Copy, PartialEq)]
pub struct Escape {
    /// The tree typed when the bound was added.
    pub span: Span,
    /// Whether avoiding the symbol leads back to it, as the `A` of `[A <: Comparable[A]] => A => A`.
    pub cyclic: bool,
}

impl Constraint {
    /// Finds the first local symbol that escaped into the bound of a variable made before it.
    pub fn escaped(&self) -> Option<Escape> {
        self.escaped
    }

    /// Avoids bound `bound` of local type `s`; `None`, and the avoidance cyclic, if that leads back to
    /// `s` at the same variance, where dotty overflows its stack.
    pub fn avoided_bound(
        &mut self,
        u: &mut Universe,
        (s, bound): (SymbolId, TypeId),
        at: At,
        v: i32,
    ) -> Option<TypeId> {
        if self.avoiding.contains(&(s, v)) {
            self.avoids_cyclic = true;
            return None;
        }
        self.avoiding.push((s, v));
        let avoided = self.avoided(u, bound, at, v);
        self.avoiding.pop();
        avoided
    }
}
