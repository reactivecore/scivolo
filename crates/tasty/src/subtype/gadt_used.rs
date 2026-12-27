// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Comparisons that see the GADT constraint only in match type reductions.

use super::{Cmp, TypeVars};
use crate::Universe;
use crate::gadt::GadtConstraint;
use crate::types::{Type, TypeId};

impl Universe {
    /// Whether `a <: b` holds under `vars` with the GADT constraint seen only by the match type
    /// reductions of the comparison, as `Elem[T] <: Int` for `type Elem[X] = X match { case
    /// String => Int }` and a `T` known to be `String`: dotty's comparison ending in `OK` rather
    /// than `OKwithGADTUsed`, as it reduces in a sub-comparer (`reduceMatchWith`) whose
    /// `GADTused` it drops. Fails where dotty records a GADT use: a match type on the right
    /// reduced by it, as `Int <: Elem[T]`, and an alias's arguments compared by it, as
    /// `Res[A] <: Res[Int]` for an `A` known to be `Int`, also if both reduce to the same type.
    /// A failed comparison leaves `vars` as it was.
    pub fn is_subtype_gadt_unused_in(&mut self, a: TypeId, b: TypeId, vars: &mut dyn TypeVars) -> bool {
        let mark = vars.mark();
        let gadt = std::mem::take(self.gadt_mut());
        let mut c = Cmp::new(self, vars);
        c.hidden_gadt = Some(gadt);
        let result = c.recur(a, b) && !c.gadt_needed;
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

    /// Whether `args1` conform to `args2` by the GADT constraint the comparison set aside,
    /// marking the comparison as needing it if so; false if none is set aside.
    pub fn sub_args_by_hidden_gadt(&mut self, args1: &[TypeId], args2: &[TypeId], variances: &[i8]) -> bool {
        let Some(outside) = self.show_gadt() else { return false };
        let mark = self.vars.mark();
        let conforms = self.sub_args(args1, args2, variances, &[]);
        if !conforms {
            self.vars.rollback(mark);
        }
        self.hide_gadt(Some(outside));
        self.gadt_needed |= conforms;
        conforms
    }

    /// Whether `a <: b` holds by what the GADT constraint the comparison set aside knows of `b`,
    /// marking the comparison as needing it if so; false if none is set aside. Dotty asks that
    /// before the declared bounds of `a`, so `M <: In` for `M >: L <: In` needs it.
    pub fn above_by_hidden_gadt(&mut self, a: TypeId, b: TypeId) -> bool {
        let Some(outside) = self.show_gadt() else { return false };
        let conforms = self.gadt_above(a, b);
        self.hide_gadt(Some(outside));
        self.gadt_needed |= conforms;
        conforms
    }

    /// Marks the comparison as needing the GADT constraint it set aside if the scrutinee of
    /// match type `m` refers to a type that constraint bounds (dotty's
    /// `recordGadtUsageIf(MatchType.thatReducesUsingGadt(_))`); true.
    pub fn reduced_by_hidden_gadt(&mut self, m: TypeId) -> bool {
        let Some(hidden) = &self.hidden_gadt else { return true };
        let Type::Match { scrutinee, .. } = *self.u.ty(m) else { return true };
        let bounded = |u: &Universe, t: TypeId| matches!(*u.ty(t), Type::Sym(_, s) if hidden.contains(s));
        self.gadt_needed |= self.u.any_part(scrutinee, &mut |u, t| bounded(u, t));
        true
    }
}
