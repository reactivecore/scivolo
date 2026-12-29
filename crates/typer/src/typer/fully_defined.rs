// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//! Types with all their type variables instantiated (dotty's `isFullyDefined`).

use super::implicits::dealiased_parts;
use super::{Refusal, Typer};
use std::ops::Range;
use tasty::{Type, TypeId, TypeVars, VarId};

impl Typer<'_> {
    /// `t` with every type variable in it instantiated (dotty's `isFullyDefined` with
    /// `ForceDegree.flipBottom`): in the direction its declared bounds give (`instDecision`), else
    /// from below unless its lower bound is `Nothing` or it occurs only contravariantly, as `T` of
    /// `T => Int`.
    pub fn fully_defined(&mut self, t: TypeId) -> Result<TypeId, Refusal> {
        self.fully_defined_as(t, false)
    }

    /// `fully_defined`, with dotty's `ForceDegree.all` if `bottom_ok` (`fullyDefinedType`): the
    /// variables without a direction by the variance they occur at, those of an instance next, one with a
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

    /// Checks whether `fully_defined_fail_bottom` fails on a variable of `t` without a direction or a
    /// lower bound, also one of an instance, as `T` for `T >: V` in
    /// `def m[T, V <: T](xs: List[T])(f: T => V)`; leaves the constraint as it is.
    pub fn is_undetermined(&mut self, t: TypeId) -> bool {
        let before = self.constraint.attempt();
        let fails = matches!(self.fully_defined_within(t, IfBottom::Fail, 0..usize::MAX), Err(BOTTOM));
        self.constraint.abandon(before);
        fails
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
            let mut open = self.open_occurrences(t, 1, &vars);
            if open.is_empty() {
                return Ok(t);
            }
            open.reverse();
            while let Some((v, variance)) = open.pop() {
                if self.constraint.instance(v).is_some() {
                    continue;
                }
                let from_below = self.minimizes(v, variance, bottom)?;
                self.instantiate_var_as(v, from_below, true)?;
                let instance = self.u.intern_type(Type::Var(v));
                let inner = self.zonk(instance);
                open.extend(self.open_occurrences(inner, variance, &vars).into_iter().rev());
            }
        }
        Err(Refusal::gap("type variables"))
    }

    /// Finds the variables of `vars` without instance in `t`, at variance `variance`, in written
    /// order, each with the variance it occurs at: those of `t` dealiased, also a type member of a
    /// value, as `?R` contravariant in `Spec[s.Out]` for `s: Suite { type Out = ?R }`, then those only
    /// its aliases have (dotty's `IsFullyDefinedAccumulator`).
    fn open_occurrences(&mut self, t: TypeId, variance: i8, vars: &Range<usize>) -> Vec<(VarId, i8)> {
        if !self.u.has_var(t) {
            return Vec::new();
        }
        let dealiased = dealiased_parts(&mut self.types(), t);
        let mut found: Vec<(VarId, i8)> = Vec::new();
        for t in [dealiased, t] {
            let mut open = Vec::new();
            self.u.for_each_part(t, &mut |u, part| {
                if let Some(v) = u.var(part)
                    && vars.contains(&(v.0 as usize))
                    && !open.contains(&v)
                    && found.iter().all(|&(w, _)| w != v)
                {
                    open.push(v);
                }
            });
            if !open.is_empty() {
                let variances = self.types().occurrence_variances(t);
                let at = |v: VarId| variance * variances.get(&v.0).copied().unwrap_or(0);
                found.extend(open.into_iter().map(|v| (v, at(v))));
            }
        }
        found
    }

    /// Determines whether variable `v`, which occurs at `variance`, is instantiated from below;
    /// `Err` where `bottom` lets a variable without lower bound fail (dotty's `instDecision`).
    fn minimizes(&mut self, v: VarId, variance: i8, bottom: IfBottom) -> Result<bool, Refusal> {
        let (lo, hi) = self.constraint.bounds(v);
        let no_upper = self.types().is_top_of_some_kind(hi) && !self.constraint.is_java_object_bounded(v);
        Ok(match (self.constraint.direction(self.u, v), self.constraint.has_lower_bound(v, lo)) {
            (0, true) => variance >= 0,
            (0, false) => match bottom {
                IfBottom::Ok => variance > 0 || variance == 0 && no_upper,
                IfBottom::Fail if variance >= 0 => return Err(BOTTOM),
                IfBottom::Fail | IfBottom::Flip => false,
            },
            (direction, _) => direction < 0,
        })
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
