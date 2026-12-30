// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//! Instantiating type variables (dotty's `instanceType`, `isFullyDefined`).

use super::{Refusal, Typer, Widen};
use std::ops::Range;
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
        let bound = self.with_refined_var_members(if use_lower { lo } else { hi }, forced);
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
    /// type variable.
    pub fn instantiate_var(&mut self, v: VarId, from_below: bool) -> Result<(), Refusal> {
        self.instantiate_var_as(v, from_below, false)
    }

    /// `instantiate_var`, `forced` as `instance_type` takes it; a forced instance is dealiased,
    /// keeping its annotations, as the constraint entry `isFullyDefined` leaves
    /// (`OrderingConstraint.replace`).
    fn instantiate_var_as(&mut self, v: VarId, from_below: bool, forced: bool) -> Result<(), Refusal> {
        let inst = self.instance_type(v, (from_below, forced))?;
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
        self.constraint.replace(self.u, v, inst);
        Ok(())
    }

    /// `t` with every type variable in it instantiated (dotty's `isFullyDefined` with
    /// `ForceDegree.flipBottom`): in the direction its declared bounds give (`instDecision`), else
    /// from below unless its lower bound is `Nothing` or it occurs only contravariantly, as `T` of
    /// `T => Int`.
    pub fn fully_defined(&mut self, t: TypeId) -> Result<TypeId, Refusal> {
        self.fully_defined_as(t, false)
    }

    /// `fully_defined`, with dotty's `ForceDegree.all` if `bottom_ok` (`fullyDefinedType`): the
    /// variables of each pass without a direction by their variances at its start, one with a
    /// lower bound maximized where it occurs contravariantly, one without minimized where it
    /// occurs covariantly, or invariantly without upper bound.
    pub fn fully_defined_as(&mut self, t: TypeId, bottom_ok: bool) -> Result<TypeId, Refusal> {
        let bottom = if bottom_ok { IfBottom::Ok } else { IfBottom::Flip };
        self.fully_defined_within(t, bottom, 0..usize::MAX)
    }

    /// `fully_defined` with dotty's `ForceDegree.failBottom`: `None` once a variable without a
    /// direction nor a lower bound occurs covariantly or invariantly, also one of an instance; the
    /// constraint may then keep instances made before.
    pub fn fully_defined_fail_bottom(&mut self, t: TypeId) -> Option<TypeId> {
        self.fully_defined_within(t, IfBottom::Fail, 0..usize::MAX).ok()
    }

    /// `fully_defined`, the variables made from the `fresh`th on left open.
    pub fn fully_defined_before(&mut self, t: TypeId, fresh: usize) -> Result<TypeId, Refusal> {
        self.fully_defined_within(t, IfBottom::Flip, 0..fresh)
    }

    /// `fully_defined`, the variables made before the `fresh`th left open.
    pub fn fully_defined_since(&mut self, t: TypeId, fresh: usize) -> Result<TypeId, Refusal> {
        self.fully_defined_within(t, IfBottom::Flip, fresh..usize::MAX)
    }

    fn fully_defined_within(
        &mut self,
        t: TypeId,
        bottom: IfBottom,
        vars: Range<usize>,
    ) -> Result<TypeId, Refusal> {
        for _ in 0..64 {
            let t = self.zonk(t);
            let mut open = Vec::new();
            self.u.for_each_part(t, &mut |u, part| {
                if let Some(v) = u.var(part)
                    && vars.contains(&(v.0 as usize))
                    && !open.contains(&v)
                {
                    open.push(v);
                }
            });
            if open.is_empty() {
                return Ok(t);
            }
            let variances = self.types().occurrence_variances(t);
            for v in open {
                if self.constraint.instance(v).is_some() {
                    continue;
                }
                let (lo, hi) = self.constraint.bounds(v);
                let variance = variances.get(&v.0).copied().unwrap_or(0);
                let no_upper =
                    self.types().is_top_of_some_kind(hi) && !self.constraint.is_java_object_bounded(v);
                let from_below =
                    match (self.constraint.direction(self.u, v), self.constraint.has_lower_bound(v, lo)) {
                        (0, true) => variance >= 0,
                        (0, false) => match bottom {
                            IfBottom::Ok => variance > 0 || variance == 0 && no_upper,
                            IfBottom::Fail if variance >= 0 => return Err(BOTTOM),
                            IfBottom::Fail | IfBottom::Flip => false,
                        },
                        (direction, _) => direction < 0,
                    };
                self.instantiate_var_as(v, from_below, true)?;
            }
        }
        Err(Refusal::gap("type variables"))
    }
}

/// The failure of `fully_defined_fail_bottom` on a variable it would instantiate to `Nothing`.
const BOTTOM: Refusal = Refusal::gap("type variable instantiated to Nothing");

/// What `fully_defined` does with a variable without a direction nor a lower bound (dotty's
/// `IfBottom`): minimizes it where it occurs covariantly or invariantly without upper bound and
/// maximizes it otherwise (`Ok`), fails where it occurs covariantly or invariantly and maximizes
/// it otherwise (`Fail`), or maximizes it (`Flip`).
#[derive(Clone, Copy)]
enum IfBottom {
    Ok,
    Fail,
    Flip,
}
