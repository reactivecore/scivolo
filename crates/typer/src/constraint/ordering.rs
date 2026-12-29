// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//! Bounds passed on along the ordering of the variables, which the bounds hold as variables.

use super::Constraint;
use tasty::{ANY, NOTHING, Type, TypeId, TypeVars, Universe, VarId};

impl Constraint {
    /// Adds `hi`, an upper bound of `v`, to each variable without instance that has `v` among the
    /// parts of its upper bound (dotty's `addBoundTransitively`); false if unsatisfiable.
    pub fn below_upper(&mut self, u: &mut Universe, v: VarId, hi: TypeId) -> bool {
        if hi == ANY || self.is_open_var(u, hi) || self.instance(v).is_some() {
            return true;
        }
        let below: Vec<VarId> = self.pending.iter().map(|&w| VarId(w)).filter(|&w| w != v).collect();
        below.into_iter().all(|w| {
            let parts = u.operands(self.vars[w.0 as usize].hi, false);
            !parts.into_iter().any(|p| self.unified(u, p) == Some(v)) || self.propagated(u, w, hi, false)
        })
    }

    /// Finds the variable without instance that `t` is, also as the instance of others.
    fn unified(&self, u: &Universe, mut t: TypeId) -> Option<VarId> {
        loop {
            let v = u.var(t)?;
            let Some(instance) = self.instance(v) else { return Some(v) };
            t = instance;
        }
    }

    /// Splits lower bound `lo` of `v` into the variables without instance `add_declared_lower_var`
    /// added and the union of its other parts, `Nothing` if there are none.
    pub fn split_declared(&self, u: &mut Universe, v: VarId, lo: TypeId) -> (Vec<VarId>, TypeId) {
        let declared = |c: &Self, u: &Universe, p| {
            u.var(p).filter(|&w| c.is_open_var(u, p) && c.is_declared_lower_var(v, w))
        };
        let parts = u.operands(lo, true);
        let vars: Vec<VarId> = parts.iter().filter_map(|&p| declared(self, u, p)).collect();
        if vars.is_empty() {
            return (vars, lo);
        }
        let rest: Vec<TypeId> = parts.into_iter().filter(|&p| declared(self, u, p).is_none()).collect();
        (vars, rest.into_iter().reduce(|a, b| u.lub(a, b)).unwrap_or(NOTHING))
    }

    /// Adds variable `w`, a declared lower bound of a variable of upper bound `hi`, as a declared
    /// lower bound to the variables without instance among the parts of `hi`, and the other parts
    /// as upper bounds to `w` (dotty's `addOneBound`, which compares `w` as a type); false if
    /// unsatisfiable.
    pub fn below_declared(&mut self, u: &mut Universe, w: VarId, hi: TypeId) -> bool {
        let lo = u.intern_type(Type::Var(w));
        u.operands(hi, false).into_iter().all(|part| match u.var(part) {
            Some(above) if above == w => true,
            Some(above) if self.is_open_var(u, part) => self.add_declared_lower_var(u, above, w),
            _ => self.satisfiable(u, lo, part),
        })
    }
}
