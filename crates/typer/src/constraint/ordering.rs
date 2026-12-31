// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//! Bounds passed on along the ordering of the variables, which the bounds hold as variables.

use super::Constraint;
use super::selected::is_selected_on_var;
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
            let above = self.open_parts(u, self.vars[w.0 as usize].hi, false);
            !above.contains(&v) || self.propagated(u, w, hi, false)
        })
    }

    /// Adds the upper bounds of `above` and of the variables above it that are types to `v`, just ordered below it, if it is a variable
    /// without instance: `String` to `?T` for `?T <: ?A` and `?A <: String` (dotty's `addLess`); false
    /// if unsatisfiable. A type member of another variable is left to `satisfies_selected`.
    pub fn below_upper_types(&mut self, u: &mut Universe, v: VarId, above: TypeId) -> bool {
        let Some(w) = self.unified(u, above) else { return true };
        let mut types: Vec<TypeId> =
            self.with_above(u, w).into_iter().flat_map(|a| self.upper_types(u, a)).collect();
        types.retain(|&hi| hi != ANY && !is_selected_on_var(u, hi));
        types.into_iter().all(|hi| self.propagated(u, v, hi, false))
    }

    /// Adds the lower bounds of the variables below `v` that are types to `above`, if it is a variable
    /// without instance that `v` was just ordered below and the lower bound of `v` has variables: `A`
    /// to `?U` for `?T <: ?U`, `?T >: ?s.St`, where `?s.St` is `?V`, and `?V >: A` (dotty's
    /// `addLess`); false if unsatisfiable.
    pub fn above_lower_types(&mut self, u: &mut Universe, v: VarId, above: TypeId) -> bool {
        let Some(w) = self.unified(u, above).filter(|_| u.has_var(self.bounds(v).0)) else { return true };
        let below: Vec<VarId> = self.pending_from(0).filter(|&x| x != v && self.is_less(u, x, v)).collect();
        below.into_iter().all(|x| {
            let lo = self.bounds(x).0;
            lo == NOTHING || u.has_var(lo) || self.propagated(u, w, lo, true)
        })
    }

    /// Checks whether uninstantiated variable `a` is bounded by `b`, also through other variables, as
    /// `?T <: ?A` and `?A <: ?B` for `m(get(of(1)), "a")` with `def m[A, B >: A](a: A, b: B)`: `b` an
    /// intersection operand of the upper bound of `a` or of a variable above it, or one of these a
    /// union operand of `b`'s lower bound (dotty's `isLess`).
    pub fn is_less(&self, u: &Universe, a: VarId, b: VarId) -> bool {
        let above = self.with_above(u, a);
        let below = self.open_parts(u, self.bounds(b).0, true);
        above[1..].contains(&b)
            || below.into_iter().any(|w| above.contains(&w) && !self.is_declared_lower_var(u, b, w))
    }

    /// Checks whether a variable above `v` has the upper bound `hi`, which `v` so has too.
    pub fn is_bounded_above_by(&self, u: &Universe, v: VarId, hi: TypeId) -> bool {
        self.with_above(u, v)[1..].iter().any(|&w| self.upper_types(u, w).contains(&hi))
    }

    /// Checks whether an upper bound of `v` that is a type conforms to `hi`, so that `hi` has been passed on
    /// from `v`: on a cycle of variables, as `?L <: ?A <: ?B <: ?L`, it comes back to `v`.
    pub fn is_own_bound(&self, u: &mut Universe, v: VarId, hi: TypeId) -> bool {
        self.upper_types(u, v).into_iter().any(|own| own == hi || u.is_subtype(own, hi))
    }

    /// Finds `a` and the variables above it by the upper bounds, `a` first.
    fn with_above(&self, u: &Universe, a: VarId) -> Vec<VarId> {
        let mut above = vec![a];
        let mut next = 0;
        while next < above.len() {
            let hi = self.bounds(above[next]).1;
            for w in self.open_parts(u, hi, false) {
                if !above.contains(&w) && !self.is_declared_upper_var(u, above[next], w) {
                    above.push(w);
                }
            }
            next += 1;
        }
        above
    }

    /// Passes on that the lower bound `Nothing` of `v` counts as one to the variables without
    /// instance among the parts of `hi`, its upper bound, and those above them (dotty's `addLess`,
    /// which adds the lower bound of `v` to them).
    pub fn pass_bottom(&mut self, u: &Universe, v: VarId, hi: TypeId) {
        if !self.vars[v.0 as usize].bottom_bounded {
            return;
        }
        for w in self.open_parts(u, hi, false) {
            let above: Vec<VarId> =
                self.pending_from(0).filter(|&a| a == w || self.is_less(u, w, a)).collect();
            for a in above {
                self.log_change(a.0 as usize);
                self.vars[a.0 as usize].bottom_bounded = true;
            }
        }
    }

    /// Passes on, as `pass_bottom`, what counts for the variables among the parts of lower bound
    /// `lo` of `v`.
    pub fn pass_bottoms(&mut self, u: &mut Universe, lo: TypeId, v: VarId) {
        if u.has_var(lo) {
            let above = u.intern_type(Type::Var(v));
            for w in self.open_parts(u, lo, true) {
                self.pass_bottom(u, w, above);
            }
        }
    }

    /// Joins `lo`, the lower bound of `v`, with the variables below `v`, the newest first, as
    /// `String | ?A` of `?C` for `m(Cat(), co("a"))` with `def m[A <: An, C >: A](a: A, c: Co[C])`,
    /// but for those that stand for the value of a parameter, whose bounds `v` has too. One made in
    /// an inner scope, as the `?A` of `x => List(x)`, whose bounds refer to `x`, is replaced by one
    /// without (dotty's `fullLowerBound` and `atLevel`). One below another of them is left out, as
    /// `?X` of `?U` for `?X <: ?T` and `?T <: ?U` (dotty's `minLower`).
    pub fn full_lower_bound(&mut self, u: &mut Universe, v: VarId, lo: TypeId) -> TypeId {
        let others =
            self.pending_from(0).filter(|&w| w != v && !self.is_dependent(w) && self.is_less(u, w, v));
        let mut below: Vec<VarId> = others.collect();
        if below.len() > 1 {
            let all = below.clone();
            let is_below = |a, b| a != b && self.is_less(u, a, b) && !self.is_less(u, b, a);
            below.retain(|&w| !all.iter().any(|&x| is_below(w, x)));
        }
        let at = self.vars[v.0 as usize].at;
        below.into_iter().rev().fold(lo, |lo, w| {
            let mut var = u.intern_type(Type::Var(w));
            if self.vars[w.0 as usize].at.nesting > at.nesting && self.leveled(u, var, at) {
                var = self.instance(w).unwrap_or(var);
            }
            u.lub_in(lo, var, self)
        })
    }

    /// Determines the upper bound of `v` without the variables above it, `Any` if there is no other
    /// part; a variable that is a declared bound stays (dotty's `nonParamBounds`).
    pub fn type_above(&self, u: &mut Universe, v: VarId) -> TypeId {
        let ordered = |p: &TypeId| u.var(*p).is_some_and(|w| !self.is_declared_upper_var(u, v, w));
        let parts: Vec<TypeId> = u.operands(self.bounds(v).1, false);
        let parts: Vec<TypeId> = parts.into_iter().filter(|p| !ordered(p)).collect();
        parts.into_iter().reduce(|a, b| u.intern_type(Type::And(a, b))).unwrap_or(ANY)
    }

    /// Finds the operands of the upper bound of `v` that are types: no variables above it, nor a
    /// union with `v`, the instance of one that was, as `?A | Int` for `?A`; `Any` if none is left
    /// (dotty's `nonParamBounds`, and `validBoundFor` when it replaces a variable).
    pub fn upper_types(&self, u: &Universe, v: VarId) -> Vec<TypeId> {
        let is_type = |&p: &TypeId| match u.var(p).and_then(|w| self.settled_var(u, w)) {
            Some(w) => self.is_declared_upper_var(u, v, w),
            None => {
                let instance = u.var(p).and_then(|w| self.settled_instance(u, w));
                instance.is_none_or(|t| !self.open_parts(u, t, true).contains(&v))
            }
        };
        let types: Vec<TypeId> = u.operands(self.bounds(v).1, false).into_iter().filter(is_type).collect();
        if types.is_empty() { vec![ANY] } else { types }
    }

    /// Finds the type that is no variable that `v` stands for as the instance of others.
    fn settled_instance(&self, u: &Universe, mut v: VarId) -> Option<TypeId> {
        loop {
            let instance = self.instance(v)?;
            match u.var(instance) {
                Some(w) => v = w,
                None => return Some(instance),
            }
        }
    }

    /// Finds the variables without instance among the operands of `t`, a union if `union` else an
    /// intersection, those that are the instance of another included.
    pub fn open_parts(&self, u: &Universe, t: TypeId, union: bool) -> Vec<VarId> {
        u.operands(t, union).into_iter().filter_map(|p| self.unified(u, p)).collect()
    }

    /// Finds the variable without instance that `t` is, also as the instance of others.
    fn unified(&self, u: &Universe, t: TypeId) -> Option<VarId> {
        self.settled_var(u, u.var(t)?)
    }

    /// Finds the variable without instance that `v` is or stands for as the instance of others.
    pub fn settled_var(&self, u: &Universe, mut v: VarId) -> Option<VarId> {
        while let Some(instance) = self.instance(v) {
            v = u.var(instance)?;
        }
        Some(v)
    }

    /// Splits lower bound `lo` of `v` into the variables without instance `add_declared_lower_var`
    /// added and the union of its other parts, `Nothing` if there are none.
    pub fn split_declared(&self, u: &mut Universe, v: VarId, lo: TypeId) -> (Vec<VarId>, TypeId) {
        let declared = |c: &Self, u: &Universe, p| {
            u.var(p).filter(|&w| c.is_open_var(u, p) && c.is_declared_lower_var(u, v, w))
        };
        let parts = u.operands(lo, true);
        let vars: Vec<VarId> = parts.iter().filter_map(|&p| declared(self, u, p)).collect();
        if vars.is_empty() {
            return (vars, lo);
        }
        let rest: Vec<TypeId> = parts.into_iter().filter(|&p| declared(self, u, p).is_none()).collect();
        (vars, rest.into_iter().reduce(|a, b| u.lub(a, b)).unwrap_or(NOTHING))
    }

    /// Checks whether `w` is an operand of the lower bound of `v` as a declared bound already.
    fn has_declared_lower_var(&self, u: &Universe, v: VarId, w: VarId) -> bool {
        self.is_declared_lower_var(u, v, w) && self.open_parts(u, self.bounds(v).0, true).contains(&w)
    }

    /// Adds variable `w`, a declared lower bound of a variable of upper bound `hi`, as a declared
    /// lower bound to the variables without instance among the parts of `hi`, and the other parts
    /// as upper bounds to `w` (dotty's `addOneBound`, which compares `w` as a type); false if
    /// unsatisfiable.
    pub fn below_declared(&mut self, u: &mut Universe, w: VarId, hi: TypeId) -> bool {
        let lo = u.intern_type(Type::Var(w));
        u.operands(hi, false).into_iter().all(|part| match u.var(part) {
            Some(above) if above == w => true,
            Some(above) if self.has_declared_lower_var(u, above, w) => true,
            Some(above) if self.is_open_var(u, part) => self.add_declared_lower_var(u, above, w),
            _ => self.satisfiable(u, lo, part),
        })
    }
}
