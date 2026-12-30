// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//! Types with all their type variables instantiated (dotty's `isFullyDefined`).

use super::{Refusal, Typer};
use rustc_hash::FxHashMap;
use std::ops::Range;
use tasty::{TypeId, TypeVars, VarId};

/// How often `fully_defined` starts again with the variables of the instances it made from above.
const MAX_ROUNDS: u32 = 64;

impl Typer<'_> {
    /// `t` with every type variable in it instantiated (dotty's `isFullyDefined` with
    /// `ForceDegree.flipBottom`): in the direction its declared bounds give (`instDecision`), else
    /// from below unless its lower bound is `Nothing` or it occurs only contravariantly, as `T` of
    /// `T => Int`.
    pub fn fully_defined(&mut self, t: TypeId) -> Result<TypeId, Refusal> {
        self.fully_defined_as(t, false)
    }

    /// `fully_defined`, with dotty's `ForceDegree.all` if `bottom_ok` (`fullyDefinedType`): a variable
    /// without a direction by the variance it occurs at, one without lower bound from below where it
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

    /// Gives parameter type `t` of a function value expected as function type `pt` with the variables
    /// in it instantiated, those that occur invariantly in `pt`, also by the bounds of others,
    /// improved (`instantiate_improved`); a variable the improvement makes is left open.
    pub fn fully_defined_formal(&mut self, t: TypeId, pt: Option<TypeId>) -> Result<TypeId, Refusal> {
        let improved = pt.map(|pt| self.types().variances(pt, None, 0)).unwrap_or_default();
        self.fully_defined_improved(t, IfBottom::Flip, 0..self.constraint.count(), improved)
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
        self.fully_defined_improved(t, bottom, vars, FxHashMap::default())
    }

    fn fully_defined_improved(
        &mut self,
        t: TypeId,
        bottom: IfBottom,
        vars: Range<usize>,
        mut variances: FxHashMap<u32, i8>,
    ) -> Result<TypeId, Refusal> {
        for _ in 0..MAX_ROUNDS {
            let t = self.zonk(t);
            if !self.has_open_var(t, &vars) {
                return Ok(t);
            }

            let vars = vars.clone();
            let mut walk = Walk { bottom, vars, variances, aliases: false, above: Vec::new() };
            self.define_parts(t, 1, &mut walk)?;
            if walk.above.is_empty() && self.zonk(t) == t {
                walk = Walk { bottom: bottom.for_aliases(), aliases: true, ..walk };
                self.define_parts(t, 1, &mut walk)?;
            }
            for v in walk.above {
                if self.constraint.instance(v).is_none() {
                    self.instantiate_var_as(v, false, true)?;
                }
            }
            variances = walk.variances;
        }
        Err(Refusal::gap("type variables"))
    }

    /// Checks whether `t` has a variable of `vars` without instance.
    fn has_open_var(&mut self, t: TypeId, vars: &Range<usize>) -> bool {
        self.u.has_var(t) && self.open_vars(t).iter().any(|v| vars.contains(&(v.0 as usize)))
    }

    /// Instantiates the variables without instance in `t`, which occurs at variance `variance`, in
    /// written order, each instance walked next; those to be instantiated from above only for the
    /// variance they occur at are left to `walk.above`, as another occurrence may decide otherwise:
    /// `R` of `(R, B)` in `Fun[R1, (R, B)]` with `R1 <: R` for `class Fun[-R, +A]`. An alias counts as
    /// what it stands for, unless `walk.aliases` or it is applied to arguments and stands for a match
    /// type, as `Elem[C]` (dotty's `IsFullyDefinedAccumulator.apply`).
    fn define_parts(&mut self, t: TypeId, variance: i8, walk: &mut Walk) -> Result<(), Refusal> {
        if !self.u.has_var(t) {
            return Ok(());
        }
        let t = self.zonk(t);
        let match_alias = self.u.applied(t).is_some() && self.u.underlying_match(t).is_some();
        let t = if walk.aliases || match_alias { t } else { self.u.dealias(t) };
        let Some(v) = self.u.var(t) else {
            for (part, variance) in self.u.parts_at(t, variance) {
                self.define_parts(part, variance, walk)?;
            }
            return Ok(());
        };
        if !walk.vars.contains(&(v.0 as usize)) || self.constraint.instance(v).is_some() {
            return Ok(());
        }

        let from_below = match self.decision(v, variance, walk.bottom)? {
            Decision::Below => true,
            Decision::Above => false,
            Decision::AboveLast => {
                if !walk.above.contains(&v) {
                    walk.above.push(v);
                }
                return Ok(());
            }
        };
        let invariant = walk.variances.get(&v.0) == Some(&0);
        if from_below && invariant && self.instantiate_improved(v)? {
            return Ok(());
        }
        self.instantiate_var_as(v, from_below, true)?;
        self.define_parts(t, variance, walk)
    }

    /// Determines how variable `v`, which occurs at `variance`, is instantiated; `Err` where `bottom`
    /// lets a variable without lower bound fail (dotty's `instDecision`).
    fn decision(&mut self, v: VarId, variance: i8, bottom: IfBottom) -> Result<Decision, Refusal> {
        let direction = self.constraint.direction(self.u, v);
        if direction != 0 {
            return Ok(if direction < 0 { Decision::Below } else { Decision::Above });
        }
        let below = if self.constraint.has_lower_bound(v, self.constraint.bounds(v).0) {
            variance >= 0
        } else {
            match bottom {
                IfBottom::Ok => variance > 0 || variance == 0 && !self.has_upper_bound(v),
                IfBottom::Fail if variance >= 0 => return Err(BOTTOM),
                IfBottom::Fail | IfBottom::Flip => false,
            }
        };
        Ok(if below { Decision::Below } else { Decision::AboveLast })
    }

    /// Checks whether `v` has an upper bound other than the variables above it (dotty's
    /// `hasUpperBound`).
    fn has_upper_bound(&mut self, v: VarId) -> bool {
        let hi = self.constraint.type_above(self.u, v);
        !self.types().is_top_of_some_kind(hi) || self.constraint.is_java_object_bounded(v)
    }
}

/// The state of `define_parts`.
struct Walk {
    bottom: IfBottom,
    /// The variables to instantiate.
    vars: Range<usize>,
    /// The variances of variables in the expected type of a function value whose parameters `t` is
    /// for: an invariant one has an improved instance (dotty's `canImprove`).
    variances: FxHashMap<u32, i8>,
    /// Whether aliases are walked as written, with the arguments they drop.
    aliases: bool,
    /// The variables to instantiate from above last (dotty's `toMaximize`).
    above: Vec<VarId>,
}

/// How a variable is instantiated (dotty's `Decision`).
enum Decision {
    Below,
    Above,
    /// From above unless another occurrence decides before the end of the type.
    AboveLast,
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

impl IfBottom {
    /// Determines what applies to a variable that only an alias has, as `T` of `K[T]` for
    /// `type K[T] = Int`, which dotty leaves as it is: none fails.
    fn for_aliases(self) -> IfBottom {
        match self {
            IfBottom::Fail => IfBottom::Flip,
            other => other,
        }
    }
}
