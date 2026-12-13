// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala

use super::Typer;
use crate::constraint::Constraint;
use tasty::approx::{self, Approx};
use tasty::{TypeId, TypeVars, Universe};

impl Typer<'_> {
    /// Replaces each occurrence of an open type variable in expected type `t` by its upper bound
    /// where it is covariant and by its lower bound where contravariant, as `T => T` is shown as
    /// `Nothing => AnyVal` for `T <: AnyVal` (dotty's `TypeMismatch.reported` map at variance
    /// -1); keeps the invariant ones.
    pub fn vars_by_reported_bounds(&mut self, t: TypeId) -> TypeId {
        let zonked = self.zonk(t);
        reported(self.u, &self.constraint, zonked, 1)
    }
}

/// Maps `t` at variance `v` as `vars_by_reported_bounds` does.
fn reported(u: &mut Universe, constraint: &Constraint, t: TypeId, v: i8) -> TypeId {
    if let Some(var) = u.var(t) {
        if v == 0 || !constraint.is_pending(var) {
            return t;
        }
        let (lo, hi) = TypeVars::bounds(constraint, var);
        return if v > 0 { hi } else { lo };
    }
    approx::map_over(u, t, v, &mut |u, part, v| Approx::Exact(reported(u, constraint, part, v))).hi()
}
