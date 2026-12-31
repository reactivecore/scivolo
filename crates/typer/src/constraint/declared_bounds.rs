// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//   compiler/src/dotty/tools/dotc/core/OrderingConstraint.scala
//! Declared bounds added to a new variable, those that are types told from orderings.

use super::Constraint;
use tasty::{NOTHING, Type, TypeId, TypeVars, Universe, VarId};

/// Variable `bound`, a declared upper bound of `through`, as the bound of a variable below it.
pub struct PassedBound {
    bound: VarId,
    through: VarId,
}

impl Constraint {
    /// Adds `lo` as the declared lower bound of `v`, whose declared upper bound is set, unchecked
    /// against it and not passed on to the variables above `v`: as `A >: L <: U` for parameters `L`
    /// and `U` of a trait, where `L <: U` holds for no reason in scope, as `L1 >: L <: In1` for a
    /// sibling `In1 <: In` where `L <: In` does not hold, and kept where it is below `Nothing`, as
    /// `A >: P` for `type P <: Nothing` (dotty's `addToConstraint`).
    pub fn add_declared_lower(&mut self, v: VarId, lo: TypeId) {
        let (_, hi) = self.bounds(v);
        self.set(v, lo, hi);
    }

    /// Takes declared lower bound `lo` of `v`, just made and bounded by it, as it is written if it
    /// is a hard union: `v` does not count as bounded by a hard one, but the union of the types in
    /// `lo` stays hard, as `Dog | Cat` of `B` in `def m[A, B >: Dog | Cat | A]`, joined softly with
    /// the bounds the variables in it have (dotty's `addToConstraint`, whose `stripParams` splits
    /// off the variables).
    pub fn keep_declared_union(&mut self, u: &mut Universe, v: VarId, lo: TypeId) {
        if !self.vars[v.0 as usize].hard {
            return;
        }
        let (own, hi) = self.bounds(v);
        let (vars, types): (Vec<TypeId>, Vec<TypeId>) =
            u.operands(lo, true).into_iter().partition(|&p| self.is_open_var(u, p));
        let own: Vec<TypeId> = u.operands(own, true).into_iter().filter(|p| !types.contains(p)).collect();
        let types = match vars.is_empty() {
            true => Some(lo),
            false => types.into_iter().reduce(|a, b| u.intern_type(Type::Or(a, b, false))),
        };
        let lo = types.into_iter().chain(own).reduce(|a, b| u.intern_type(Type::Or(a, b, true)));

        self.set(v, lo.unwrap_or(NOTHING), hi);
        self.vars[v.0 as usize].hard = false;
    }

    /// Adds variable `w`, made before the type parameters `v` belongs to, as the lower bound of `v`
    /// that is a type, not an ordering between the two: `w` keeps its upper bound, and a bound
    /// `w` gets later is not propagated to `v` (dotty's `stripParams`, which keeps a `TypeVar` in
    /// a declared bound as `X0 >: T` of `getClass` on `x: T`); false if unsatisfiable.
    pub fn add_declared_lower_var(&mut self, u: &mut Universe, v: VarId, w: VarId) -> bool {
        let lo = u.intern_type(Type::Var(w));
        self.declaring_lower(v, &[w], |c| c.add_lower(u, v, lo))
    }

    /// Passes `lo`, the lower bound of `v`, on to variable `w` above it, its variables that are
    /// declared bounds of `v` as such bounds: `Q` to `B` for `[A >: Q]` and `A <: B` (dotty's
    /// `addBoundTransitively`, which adds the bound to `B` as a type); false if unsatisfiable.
    pub fn pass_lower(&mut self, u: &mut Universe, v: VarId, w: VarId, lo: TypeId) -> bool {
        let (declared, _) = self.split_declared(u, v, lo);
        self.declaring_lower(w, &declared, |c| c.propagated(u, w, lo, true))
    }

    /// Runs `add`, which adds a lower bound to `v`, with `vars` counting as declared lower bounds of
    /// `v`; they count no longer if it fails.
    fn declaring_lower(&mut self, v: VarId, vars: &[VarId], add: impl FnOnce(&mut Self) -> bool) -> bool {
        if vars.is_empty() {
            return add(self);
        }
        let declared = self.declared_lower_vars.entry(v.0).or_default();
        let before = declared.clone();
        declared.extend(vars);
        let added = add(self);
        if !added {
            self.declared_lower_vars.insert(v.0, before);
        }
        added
    }

    /// Whether `w` bounds `v` from below as `add_declared_lower_var` added it, not by an ordering.
    pub fn is_declared_lower_var(&self, u: &Universe, v: VarId, w: VarId) -> bool {
        self.stands_for_one(u, self.declared_lower_vars.get(&v.0), w)
    }

    /// Records which variables among the operands of declared upper bound `hi` of `v` are none of
    /// `siblings`, the variables of its clause: a type that bounds `v`, not an ordering between the
    /// two, as `T` of `V` in `def m[T](a: T)[V <: T](v: V)` (dotty's `stripParams`).
    pub fn declare_upper_vars(&mut self, u: &Universe, v: VarId, hi: TypeId, siblings: &[TypeId]) {
        let vars = || siblings.iter().filter_map(|&s| u.var(s));
        if let (Some(first), Some(last)) = (vars().next(), vars().next_back()) {
            self.clauses.insert(v.0, (first, last));
        }
        for part in u.operands(hi, false) {
            if let Some(w) = u.var(part).filter(|_| !siblings.contains(&part)) {
                self.declared_upper_vars.entry(v.0).or_default().push(w);
            }
        }
    }

    /// Whether `w` may be a variable of the same clause of type parameters as `v`.
    pub fn may_be_sibling(&self, v: VarId, w: VarId) -> bool {
        self.clauses.get(&v.0).is_none_or(|&(first, last)| (first.0..=last.0).contains(&w.0))
    }

    /// Records the declared upper bounds of `through` that are variables as such bounds of `v`, which
    /// is below it, while `through` is instantiated: `Q` of `R1` for `R1 <: G` and `[G <: Q]` (dotty's
    /// `addBoundTransitively`, which copies the bound and keeps it a type).
    pub fn pass_upper_vars(&mut self, v: VarId, through: VarId) {
        let declared = self.declared_upper_vars.get(&through.0).into_iter().flatten().copied();
        let earlier = self.passed_upper_vars.get(&through.0).into_iter().flatten();
        let earlier = earlier.filter(|p| self.instance(p.through).is_some()).map(|p| p.bound);
        let passed: Vec<PassedBound> =
            declared.chain(earlier).map(|bound| PassedBound { bound, through }).collect();
        if !passed.is_empty() {
            self.passed_upper_vars.entry(v.0).or_default().extend(passed);
        }
    }

    /// Whether `w` bounds `v` from above as `declare_upper_vars` recorded it, or a variable that was
    /// above `v`.
    pub fn is_declared_upper_var(&self, u: &Universe, v: VarId, w: VarId) -> bool {
        self.stands_for_one(u, self.declared_upper_vars.get(&v.0), w)
            || self.passed_upper_vars.get(&v.0).into_iter().flatten().any(|p| {
                self.instance(p.through).is_some()
                    && (p.bound == w || self.settled_var(u, p.bound) == Some(w))
            })
    }

    /// Whether `w` is one of `declared` or the variable one of them is instantiated to.
    fn stands_for_one(&self, u: &Universe, declared: Option<&Vec<VarId>>, w: VarId) -> bool {
        declared.into_iter().flatten().any(|&d| d == w || self.settled_var(u, d) == Some(w))
    }
}
