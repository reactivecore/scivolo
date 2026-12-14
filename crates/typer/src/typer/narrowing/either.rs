// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! One of two pattern constraints, keeping only what both need (dotty's `necessaryEither`).

use super::super::Typer;
use crate::constraint::Constraint;
use tasty::{Changes, GadtChanges, Mark, SymbolId, TypeId, TypeVars, Universe, VarId};

/// The constraint and the GADT constraint before a comparison, whose changes may be undone and
/// made again.
#[derive(Clone, Copy)]
pub struct ConstraintMark {
    vars: Mark,
    gadt: Mark,
}

/// The changes a comparison made, undone: those to the constraint with the bounds its changed
/// variables got, those to the GADT constraint, and the symbols that had before.
pub struct Undone {
    changes: Changes,
    bounds: Vec<(TypeId, TypeId)>,
    gadt: Option<GadtChanges>,
    registered: Vec<SymbolId>,
}

impl ConstraintMark {
    /// Records the constraint and the GADT constraint.
    pub fn take(t: &Typer) -> Self {
        ConstraintMark { vars: t.constraint.mark(), gadt: t.u.gadt().mark() }
    }

    /// Undoes the changes to both made since.
    pub fn rollback(self, t: &mut Typer) {
        t.constraint.rollback(self.vars);
        t.u.gadt_mut().rollback(self.gadt);
    }

    /// Undoes the changes to both made since and gives them, to make again.
    pub fn undo(self, t: &mut Typer) -> Undone {
        let (changes, gadt) = (t.constraint.changes_since(self.vars), t.u.gadt().changes_since(self.gadt));
        let bounds = var_bounds(&t.constraint, &changes.vars);
        self.rollback(t);
        Undone { changes, bounds, gadt, registered: t.u.gadt().symbols().collect() }
    }

    /// Keeps the changes of one of two comparisons that hold, `left` undone and the other made
    /// since: the one the other subsumes, else neither.
    pub fn keep_weaker(self, t: &mut Typer, left: Undone) {
        let right = self.undo(t);
        let mut vars = left.changes.vars.clone();
        vars.extend(right.changes.vars.iter().filter(|v| !left.changes.vars.contains(v)));
        let pre = var_bounds(&t.constraint, &vars);
        let (l, r) = (left.bounds_of(&vars, &pre), right.bounds_of(&vars, &pre));
        let registered = &left.registered;
        if subsumes(t.u, &l, &r, &pre)
            && t.u.gadt_subsumes(left.gadt.as_ref(), right.gadt.as_ref(), registered)
        {
            right.redo(t);
        } else if subsumes(t.u, &r, &l, &pre)
            && t.u.gadt_subsumes(right.gadt.as_ref(), left.gadt.as_ref(), registered)
        {
            left.redo(t);
        }
    }
}

impl Undone {
    /// Makes the changes again.
    pub fn redo(self, t: &mut Typer) {
        t.constraint.redo(self.changes);
        if let Some(g) = self.gadt {
            t.u.gadt_mut().redo(g);
        }
    }

    /// Lists the bounds of `vars` after the changes, `pre` those before them.
    fn bounds_of(&self, vars: &[VarId], pre: &[(TypeId, TypeId)]) -> Vec<(TypeId, TypeId)> {
        let changed = |v| self.changes.vars.iter().position(|&w| w == v);
        vars.iter().zip(pre).map(|(&v, &pre)| changed(v).map_or(pre, |i| self.bounds[i])).collect()
    }
}

/// Whether `first` holds, or else `second`; when both do, the constraints and GADT constraint
/// of the one the other subsumes, else those before both (dotty's `necessaryEither`).
pub fn either(
    t: &mut Typer,
    first: impl FnOnce(&mut Typer) -> bool,
    second: impl FnOnce(&mut Typer) -> bool,
) -> bool {
    let before = ConstraintMark::take(t);
    if !first(t) {
        return second(t);
    }
    let left = before.undo(t);
    if second(t) {
        before.keep_weaker(t, left);
    } else {
        before.rollback(t);
        left.redo(t);
    }
    true
}

/// Lists the bounds of `vars`, both an instance if a variable has one.
fn var_bounds(constraint: &Constraint, vars: &[VarId]) -> Vec<(TypeId, TypeId)> {
    vars.iter().map(|&v| constraint.instance(v).map_or_else(|| constraint.bounds(v), |t| (t, t))).collect()
}

/// Tells whether the bounds `c1` lie within the bounds `c2`: always if `c2` is `pre`, never if only
/// `c1` is (dotty's `subsumes`).
fn subsumes(
    u: &mut Universe,
    c1: &[(TypeId, TypeId)],
    c2: &[(TypeId, TypeId)],
    pre: &[(TypeId, TypeId)],
) -> bool {
    if c2 == pre {
        return true;
    }
    if c1 == pre {
        return false;
    }
    c1.iter().zip(c2).all(|(&(lo1, hi1), &(lo2, hi2))| u.is_subtype(lo2, lo1) && u.is_subtype(hi1, hi2))
}
