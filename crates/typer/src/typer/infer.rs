// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//! Instantiating type variables (dotty's `instanceType`).

use super::skolem_unions::{is_class_type, joined_skolems};
use super::{Refusal, Typer, Widen};
use tasty::{Type, TypeId, TypeVars, VarId};

impl Typer<'_> {
    /// `v`'s lower bound widened below `v`, which may constrain `v`, or its upper bound unless that
    /// contains `v` (dotty's `approximation`), simplified
    /// after instantiating the type variables of its match aliases (dotty's `instanceType`); a
    /// member of an instantiated variable reduced through its refinement, dealiased if `forced`
    /// (`isFullyDefined`).
    pub fn instance_type(&mut self, v: VarId, (from_below, forced): (bool, bool)) -> Result<TypeId, Refusal> {
        let (lo, hi) = self.constraint.bounds(v);
        let use_lower = from_below || self.open_vars(hi).contains(&v);
        let lo = if use_lower { self.without_own_members(v, lo).1 } else { lo };
        let bound = if use_lower { self.constraint.full_lower_bound(self.u, v, lo) } else { hi };
        let bound = self.with_refined_var_members(bound, forced);
        let inst = self.zonk(bound);
        let inst = if use_lower { inst } else { self.constraint.met_upper(self.u, hi, inst) };
        let inst = self.with_match_alias_vars_defined(inst);
        let inst = self.simplified_inferred(inst);
        if !from_below {
            if self.constraint.is_java_object_bounded(v) && self.is_exactly_any(inst) {
                return Ok(self.u.intern_type(Type::Sym(None, self.u.defn().from_java_object)));
            }
            return Ok(inst);
        }
        let widen = if self.constraint.is_hard(v) { Widen::Singletons } else { Widen::Unions };
        let bound = self.u.intern_type(Type::Var(v));
        self.widen_inferred(inst, bound, widen)
    }

    /// Instantiates type variable `v` to its instance type, from its lower bound if `from_below`
    /// else its upper bound (dotty's `TypeVar.instantiate`). Refuses an instance that contains `v`,
    /// a union or intersection of type constructors (`List | Option`) and a singleton below another
    /// type variable. Finding the instance may unify `v` with a variable in it, as `?A >: ?B | Env
    /// <: ?B`; it is then found again from the bounds of both.
    pub fn instantiate_var(&mut self, v: VarId, from_below: bool) -> Result<(), Refusal> {
        self.instantiate_var_as(v, from_below, false)
    }

    /// `instantiate_var`, `forced` as `instance_type` takes it; a forced instance is dealiased,
    /// keeping its annotations, as the constraint entry `isFullyDefined` leaves
    /// (`OrderingConstraint.replace`).
    pub fn instantiate_var_as(&mut self, v: VarId, from_below: bool, forced: bool) -> Result<(), Refusal> {
        let before = self.constraint.bounds(v);
        let mut inst = self.instance_type(v, (from_below, forced))?;
        if self.constraint.bounds(v) != before && self.open_vars(inst).contains(&v) {
            inst = self.instance_type(v, (from_below, forced))?;
        }
        let (lo, hi) = self.constraint.bounds(v);
        let inst = if lo == hi { inst } else { self.without_lifted(v, inst, from_below)? };
        let hi = self.zonk(hi);
        if from_below
            && self.u.var(hi).is_some()
            && !self.is_below_singleton(hi, 0)
            && let widened = self.widen_singletons(inst, false)
            && self.types().module_ref(widened) != inst
        {
            return Err(Refusal::gap("singleton instance below another type variable"));
        }
        if self.open_vars(inst).contains(&v) {
            return Err(Refusal::gap("type variable instantiated to a type containing it"));
        }
        if let Type::And(a, b) | Type::Or(a, b, _) = *self.u.ty(inst)
            && (self.type_arity(a) > 0 || self.type_arity(b) > 0)
        {
            return Err(Refusal::gap(
                "type variable instantiated to an intersection or union of type constructors",
            ));
        }

        let inst = if forced { self.u.replacement(inst) } else { inst };
        let selected = self.constraint.bounds_selected_on(self.u, v);
        let (values, _) = self.without_own_members(v, self.constraint.bounds(v).0);
        self.constraint.replace(self.u, v, inst);
        if !self.constraint.satisfies_selected(self.u, &selected) {
            return Err(Refusal::gap("type member of inferred values with different aliases"));
        }

        for value in values {
            if self.constraint.instance(value).is_none() {
                self.instantiate_var(value, true)?;
            }
        }
        if self.u.applied(inst).is_some() && is_class_type(self.u, inst) {
            self.open_vars(inst).into_iter().for_each(|w| self.join_value(w));
        }
        Ok(())
    }

    /// Instantiates `v` to a new skolem if it stands for an argument that is a union whose parts
    /// became equal, as the `s` of `In[s.St]`, the instance of `X` in
    /// `id(q(if c then of(1) else of(2)))` for `def q(s: S): In[s.St]`: dotty maps that instance
    /// where it joins it with the type of the argument.
    fn join_value(&mut self, v: VarId) {
        let lo = self.zonk(self.constraint.bounds(v).0);
        let joined = joined_skolems(self.u, lo);
        if joined != lo && matches!(self.u.ty(lo), Type::Skolem(..)) {
            self.constraint.replace(self.u, v, joined);
        }
    }
}
