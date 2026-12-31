// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//! Where type variables occur in a type: covariantly, contravariantly or both (dotty's
//! `variances`).

use super::type_ops::TypeOps;
use rustc_hash::FxHashMap;
use tasty::{ANY, NOTHING, Type, TypeId, TypeVars, VarId};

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
            let (lo, hi) = self.added_bounds(VarId(var));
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

    /// Gives the operands of the bounds of `v` that were added since its declaration, where the
    /// variables occur: `?B` declared as `B >: List[A]` has none, as dotty keeps `A` of a declared
    /// bound as the parameter it is, no type variable.
    fn added_bounds(&mut self, v: VarId) -> (TypeId, TypeId) {
        let (lo, hi) = self.constraint.bounds(v);
        let declared = (self.constraint.declared_lower(v), self.constraint.declared_upper(v).unwrap_or(ANY));
        (self.operands_without(lo, (v, declared.0), true), self.operands_without(hi, (v, declared.1), false))
    }

    /// Joins the operands of `bound`, a union if `or`, else an intersection, without the variables of
    /// the clause of `v` that its declared bound `declared` has; those of the instances of its others
    /// are kept, as `?A` of `?T >: ?S` for `?S := List[?A]`, and those of earlier calls, as `?T` of
    /// `B >: Lst[?T]` for `List(Lst(1)) ++ xs`.
    fn operands_without(&mut self, bound: TypeId, (v, declared): (VarId, TypeId), or: bool) -> TypeId {
        if !self.u.has_var(bound) || !self.u.has_var(declared) {
            return bound;
        }
        let known = self.zonk(declared);
        let known = self.u.operands(known, or);
        let bound = self.zonk(bound);
        let parts = self.u.operands(bound, or).into_iter();
        let mut kept: Vec<TypeId> =
            parts.filter(|p| self.u.var(*p).is_some() || !known.contains(p)).collect();
        kept.push(self.without_siblings(v, declared));
        let join = |a, b| self.u.intern_type(if or { Type::Or(a, b, false) } else { Type::And(a, b) });
        kept.into_iter().reduce(join).unwrap_or(if or { NOTHING } else { ANY })
    }

    /// Replaces each variable of `t` by its instance, one of the clause of `v` without by `Nothing`.
    fn without_siblings(&mut self, v: VarId, t: TypeId) -> TypeId {
        let constraint = &*self.constraint;
        self.u.map_type(t, &mut |u, part| {
            let w = u.var(part)?;
            let instance = constraint.instance(w);
            instance.or(constraint.may_be_sibling(v, w).then_some(NOTHING))
        })
    }

    /// For each type variable, the uninstantiated ones that bound it directly from below and
    /// from above, by the intersection operands of their upper and the union operands of their
    /// lower bounds that are no declared bounds (the other direction of dotty's `isLess`).
    fn var_bounded_by(&mut self) -> (FxHashMap<u32, Vec<u32>>, FxHashMap<u32, Vec<u32>>) {
        let (mut below, mut above) = (FxHashMap::default(), FxHashMap::<u32, Vec<u32>>::default());
        for VarId(w) in self.constraint.pending_from(0) {
            let (c, u) = (&*self.constraint, &*self.u);
            let (lo, hi) = c.bounds(VarId(w));
            let upper = c.open_parts(u, hi, false).into_iter();
            for x in upper.filter(|&x| !c.is_declared_upper_var(u, VarId(w), x)) {
                below.entry(x.0).or_insert_with(Vec::new).push(w);
            }
            let lower = c.open_parts(u, lo, true).into_iter();
            for x in lower.filter(|&x| !c.is_declared_lower_var(u, VarId(w), x)) {
                above.entry(x.0).or_insert_with(Vec::new).push(w);
            }
        }
        (below, above)
    }

    /// Determines the variance of each type variable occurring in `t`, as `variances` does
    /// without bounds and expected type.
    pub fn occurrence_variances(&mut self, t: TypeId) -> FxHashMap<u32, i8> {
        let mut out = FxHashMap::default();
        self.collect_variances(t, 1, &mut out);
        out
    }

    /// Adds the variances of the type variables in `t`, which occurs at variance `v`, to `out`; an
    /// applied variable with an instance counts as that, so `?B` of `?F[?B]` for `?F := List` is
    /// covariant.
    fn collect_variances(&mut self, t: TypeId, v: i8, out: &mut FxHashMap<u32, i8>) {
        let t = self.zonk(t);
        let Some(var) = self.u.var(t) else {
            let signs = self.applied_var_variances(t);
            let parts = match signs {
                Some(signs) => self.u.parts_at_args(t, v, &signs),
                None => self.u.parts_at(t, v),
            };
            return parts.into_iter().for_each(|(x, v)| self.collect_variances(x, v, out));
        };
        if let Some(inst) = self.constraint.instance(var) {
            return self.collect_variances(inst, v, out);
        }
        if self.constraint.is_pending(var) {
            add_variance(out, var.0, v);
        }
    }

    /// Gives the variances that type constructor variable `?F` declares for its parameters, if `t`
    /// applies one without instance, as `?B` of `?F[?B]` for `F[+_]` is covariant.
    fn applied_var_variances(&mut self, t: TypeId) -> Option<Vec<i8>> {
        let tycon = self.u.applied(t).map(|(tycon, _)| tycon)?;
        let tycon = self.zonk(tycon);
        let var = self.u.var(tycon)?;
        let hi = self.constraint.declared_hi(var);
        let binder = self.u.lambda(hi)?.binder;
        self.u.declared_variances(binder)
    }
}

/// Adds an occurrence of variable `var` at variance `v` to `out`: 0 if it also occurs at another.
fn add_variance(out: &mut FxHashMap<u32, i8>, var: u32, v: i8) {
    let entry = out.entry(var).or_insert(v);
    if *entry != v {
        *entry = 0;
    }
}
