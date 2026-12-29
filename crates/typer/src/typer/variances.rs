// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//! Where type variables occur in a type: covariantly, contravariantly or both (dotty's
//! `variances`).

use super::type_ops::TypeOps;
use rustc_hash::FxHashMap;
use tasty::{TypeId, TypeVars, VarId};

impl TypeOps<'_> {
    /// Determines the variance of each type variable of id `from` or later occurring in `t` or in
    /// the final result type of `pt`, or in the bounds of such a variable: 1 covariant, -1
    /// contravariant, 0 both or invariant; a variable's bounds pass its variance on to the
    /// variables in them, until no variance changes. The argument below a variable that stands for
    /// a method's parameter passes none on: dotty adds it after this
    /// (`constrainIfDependentParamRef`).
    pub fn variances(&mut self, t: TypeId, pt: Option<TypeId>, from: usize) -> FxHashMap<u32, i8> {
        let mut out = FxHashMap::default();
        self.collect_variances(t, 1, &mut out);
        if let Some(pt) = pt {
            let result = self.u.result_type(pt);
            self.collect_variances(result, 1, &mut out);
        }
        let (below, above) = self.var_bounded_by();
        let mut work: Vec<u32> = out.keys().copied().collect();
        while let Some(var) = work.pop() {
            let v = out[&var];
            let (lo, hi) = self.constraint.bounds(VarId(var));
            let mut found = FxHashMap::default();
            if v >= 0 {
                if !self.constraint.is_dependent(VarId(var)) {
                    self.collect_variances(lo, v, &mut found);
                }
                for &w in below.get(&var).into_iter().flatten() {
                    add_variance(&mut found, w, v);
                }
            }
            if v <= 0 {
                self.collect_variances(hi, v, &mut found);
                for &w in above.get(&var).into_iter().flatten() {
                    add_variance(&mut found, w, v);
                }
            }
            for (w, x) in found {
                let prev = out.get(&w).copied();
                let new = match prev {
                    Some(p) if p != x => 0,
                    _ => x,
                };
                if prev != Some(new) {
                    out.insert(w, new);
                    work.push(w);
                }
            }
        }
        out.retain(|&var, _| var as usize >= from);
        out
    }

    /// For each type variable, the uninstantiated ones that bound it directly from below and
    /// from above, by the intersection operands of their upper and the union operands of their
    /// lower bounds (the other direction of dotty's `isLess`).
    fn var_bounded_by(&mut self) -> (FxHashMap<u32, Vec<u32>>, FxHashMap<u32, Vec<u32>>) {
        let (mut below, mut above) = (FxHashMap::default(), FxHashMap::<u32, Vec<u32>>::default());
        for VarId(w) in self.constraint.pending_from(0) {
            let (lo, hi) = self.constraint.bounds(VarId(w));
            for x in self.var_factors(hi, false) {
                below.entry(x).or_insert_with(Vec::new).push(w);
            }
            let ordered = self.var_factors(lo, true).into_iter();
            for x in ordered.filter(|&x| !self.constraint.is_declared_lower_var(VarId(w), VarId(x))) {
                above.entry(x).or_insert_with(Vec::new).push(w);
            }
        }
        (below, above)
    }

    /// The variables among the top-level union (`or`) or intersection operands of `t`.
    fn var_factors(&self, t: TypeId, or: bool) -> Vec<u32> {
        self.u.operands(t, or).into_iter().filter_map(|f| Some(self.u.var(f)?.0)).collect()
    }

    /// Determines the variance of each type variable occurring in `t`, as `variances` does
    /// without bounds and expected type.
    pub fn occurrence_variances(&mut self, t: TypeId) -> FxHashMap<u32, i8> {
        let mut out = FxHashMap::default();
        self.collect_variances(t, 1, &mut out);
        out
    }

    fn collect_variances(&mut self, t: TypeId, v: i8, out: &mut FxHashMap<u32, i8>) {
        let Some(var) = self.u.var(t) else {
            let parts = self.u.parts_at(t, v);
            return parts.into_iter().for_each(|(x, v)| self.collect_variances(x, v, out));
        };
        if let Some(inst) = self.constraint.instance(var) {
            return self.collect_variances(inst, v, out);
        }
        if self.constraint.is_pending(var) {
            add_variance(out, var.0, v);
        }
    }
}

/// Adds an occurrence of variable `var` at variance `v` to `out`: 0 if it also occurs at another.
fn add_variance(out: &mut FxHashMap<u32, i8>, var: u32, v: i8) {
    let entry = out.entry(var).or_insert(v);
    if *entry != v {
        *entry = 0;
    }
}
