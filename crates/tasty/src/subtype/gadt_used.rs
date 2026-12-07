// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Comparisons that see the GADT constraint only in match type reductions.

use super::{Cmp, TypeVars};
use crate::Universe;
use crate::gadt::GadtConstraint;
use crate::types::TypeId;

impl Universe {
    /// Whether `a <: b` holds under `vars` with the GADT constraint seen only by the match type
    /// reductions of the comparison, as `Elem[T] <: Int` for `type Elem[X] = X match { case
    /// String => Int }` and a `T` known to be `String`: dotty's comparison ending in `OK` rather
    /// than `OKwithGADTUsed`, as it reduces in a sub-comparer (`reduceMatchWith`) whose
    /// `GADTused` it drops. A failed comparison leaves `vars` as it was.
    pub fn is_subtype_gadt_unused_in(&mut self, a: TypeId, b: TypeId, vars: &mut dyn TypeVars) -> bool {
        let mark = vars.mark();
        let gadt = std::mem::take(self.gadt_mut());
        let mut c = Cmp::new(self, vars);
        c.hidden_gadt = Some(gadt);
        let result = c.recur(a, b);
        let gadt = c.hidden_gadt.take();
        drop(c);
        if let Some(gadt) = gadt {
            *self.gadt_mut() = gadt;
        }
        if !result {
            vars.rollback(mark);
        }
        result
    }
}

impl Cmp<'_> {
    /// Brings back the GADT constraint the comparison set aside, for a match type reduction;
    /// gives the one it replaces for `hide_gadt`.
    pub fn show_gadt(&mut self) -> Option<GadtConstraint> {
        let gadt = self.hidden_gadt.take()?;
        Some(std::mem::replace(self.u.gadt_mut(), gadt))
    }

    /// Sets the GADT constraint aside again after a reduction, putting back `outside`, what
    /// `show_gadt` gave.
    pub fn hide_gadt(&mut self, outside: Option<GadtConstraint>) {
        if let Some(outside) = outside {
            self.hidden_gadt = Some(std::mem::replace(self.u.gadt_mut(), outside));
        }
    }
}
