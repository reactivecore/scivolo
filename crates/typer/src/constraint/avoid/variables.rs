// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//! Variables in avoided types: those nested more deeply than the avoidance and type members
//! selected on open ones.

use super::super::{At, Constraint};
use tasty::{Type, TypeId, TypeVars, Universe, VarId};

impl Constraint {
    /// A variable made `at` below `x`, nested more deeply: the one an earlier call gave if it is
    /// `x`'s lower bound, else a fresh one (dotty's `legalVar` at a negative variance).
    pub fn below_at(&mut self, u: &mut Universe, x: VarId, at: At) -> Option<TypeId> {
        let lo = self.vars[x.0 as usize].lo;
        if let Some(w) = u.var(lo)
            && self.vars[w.0 as usize].instance.is_none()
            && self.vars[w.0 as usize].at.nesting <= at.nesting
        {
            return Some(lo);
        }
        let below = self.fresh_at(u, at);
        self.add_lower(u, x, below).then_some(below)
    }

    /// Tells whether `t` is a type member selected on a variable without instance.
    pub fn selects_on_open_var(&self, u: &Universe, t: TypeId) -> bool {
        matches!(*u.ty(t), Type::Sym(Some(pre), _) if self.is_open_var(u, pre))
    }
}
