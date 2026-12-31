// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Subtyping (dotty's `TypeComparer`): one comparison for ground types and for types with type
//! variables, whose constraint the caller keeps behind `TypeVars`.

mod alias_args;
mod applied;
mod applied_gadt;
mod args;
mod assumed;
mod atoms;
mod atoms_lub;
mod binders;
mod class_symbols;
mod connectives;
mod curried;
mod either;
mod eta;
mod first;
mod fourth;
mod gadt_narrow;
mod gadt_symbols;
mod gadt_used;
mod glb;
mod harden;
mod hk;
mod join;
mod lift;
mod lub;
mod match_types;
mod meaning;
mod methods;
mod no_vars;
mod nothing;
mod null;
mod refined;
mod refined_and;
mod refined_members;
mod refs;
mod singletons;
mod stability;
mod third;
mod uncaptured;
pub mod union_members;
mod unions;
mod var_prefixes;
mod walk;

pub use gadt_symbols::GadtSymbols;
pub use match_types::{MatchTypeRules, StuckCase};
pub use no_vars::NoVars;
pub use null::NullMode;
pub use refs::Meaning;
pub use unions::Unions;

use crate::Universe;
use crate::types::{Binder, TypeId, VarId};
use rustc_hash::FxHashSet;

/// A state of a constraint to roll back to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mark(pub usize);

/// The constraint on type variables a comparison consults and extends.
pub trait TypeVars {
    /// The type `v` is instantiated to.
    fn instance(&self, v: VarId) -> Option<TypeId>;
    /// Adds `lo <: v`; `false` if that contradicts the constraint.
    fn add_lower(&mut self, u: &mut Universe, v: VarId, lo: TypeId) -> bool;
    /// Adds `v <: hi`; `false` if that contradicts the constraint.
    fn add_upper(&mut self, u: &mut Universe, v: VarId, hi: TypeId) -> bool;
    /// The lower and upper bound of `v`.
    fn bounds(&self, v: VarId) -> (TypeId, TypeId);
    /// Gives the upper bound of `v` without the variables that are ordered above it (dotty's
    /// `bounds` of a `TypeParamRef`).
    fn type_bound_above(&self, _u: &Universe, v: VarId) -> Vec<TypeId> {
        vec![self.bounds(v).1]
    }
    /// Tells whether `v` is ordered below `w`, also through other variables (dotty's `isLess`).
    fn is_ordered_below(&self, _u: &Universe, _v: VarId, _w: VarId) -> bool {
        false
    }
    /// Gives the upper bound of the type parameter `v` was made for, without what the constraint
    /// added since (dotty's `ParamRef.underlying`), as `Any` for the `A` of `def f[A](x: A)`.
    fn declared_hi(&self, v: VarId) -> TypeId {
        self.bounds(v).1
    }
    /// Marks `v` to keep the unions of its lower bound when instantiated, as after a hard union
    /// was compared below it part by part (dotty's `hardenTypeVars`).
    fn harden(&mut self, _v: VarId) {}
    /// Whether a comparison may only consult the constraint.
    fn frozen(&self) -> bool;
    /// Whether the variables stand for the type symbols of the GADT constraint, as the type binds
    /// of an inline match or quote pattern do, so a comparison with the GADT constraint frozen
    /// may only consult them.
    fn gadt_symbols(&self) -> bool {
        false
    }
    /// Tells whether a wildcard inside a type argument, as in `Option[List[? <: Int]]`, is compared
    /// with a type by the bounds of its type parameter alone, as while typing, else also by its own
    /// (dotty's `compareCaptured`, which captures any wildcard after the typer).
    fn uncaptured_in_args(&self) -> bool {
        false
    }
    fn mark(&self) -> Mark;
    fn rollback(&mut self, m: Mark);
    /// The changes since `m` that `redo` makes again after a rollback to `m`.
    fn changes_since(&self, m: Mark) -> Changes;
    fn redo(&mut self, changes: Changes);
    /// The first variable id a constraint nested in this one may take.
    fn free_var_ids(&self) -> u32 {
        match_types::CASE_VARS
    }
    /// Sets whether the comparison in progress keeps only necessary constraints, which the
    /// comparisons of bounds it starts inherit (dotty's `myNecessaryConstraintsOnly`); returns
    /// the previous setting.
    fn set_necessary(&mut self, _necessary: bool) -> bool {
        false
    }
}

/// Changes to a constraint: the variables whose bounds or instance differ from before, and
/// what the constraint needs to make them again.
pub struct Changes {
    pub vars: Vec<VarId>,
    pub redo: Box<dyn std::any::Any>,
}

impl Universe {
    /// Whether `a` is a subtype of `b`, type variables compared as themselves and the GADT
    /// constraint only consulted.
    pub fn is_subtype(&mut self, a: TypeId, b: TypeId) -> bool {
        let inferring = std::mem::replace(&mut self.gadt_mut().inferring, false);
        let result = self.is_subtype_in(a, b, &mut NoVars);
        self.gadt_mut().inferring = inferring;
        result
    }

    /// Whether `a` is a subtype of `b` under the constraint `vars`, which the comparison extends
    /// unless it is frozen; a failed comparison leaves `vars` as it was.
    pub fn is_subtype_in(&mut self, a: TypeId, b: TypeId, vars: &mut dyn TypeVars) -> bool {
        self.compare_in(a, b, vars, false)
    }

    /// `is_subtype_in` keeping of two alternative constraints only one the other subsumes, else
    /// neither (dotty's `necessarySubType`).
    pub fn is_necessary_subtype_in(&mut self, a: TypeId, b: TypeId, vars: &mut dyn TypeVars) -> bool {
        self.compare_in(a, b, vars, true)
    }

    /// Whether `a <: b` holds under the constraint `vars` as it is (dotty's `isSubTypeWhenFrozen`).
    pub fn is_subtype_frozen_in(&mut self, a: TypeId, b: TypeId, vars: &mut dyn TypeVars) -> bool {
        Cmp::new(self, vars).recur_frozen(a, b)
    }

    /// `is_subtype_frozen_in` comparing an abstract type by both its bounds, as when dotty
    /// merges a lower bound into a constraint (`withUntrustedBounds`).
    pub fn is_subtype_untrusted_in(&mut self, a: TypeId, b: TypeId, vars: &mut dyn TypeVars) -> bool {
        let mut c = Cmp::new(self, vars);
        c.untrusted = true;
        c.recur_frozen(a, b)
    }

    /// Tells whether `a <: b` holds under the constraint `vars`, which the comparison extends, the wildcard
    /// arguments of `a` compared by the bounds of their type parameters alone: a type that is no stable
    /// value's, on which dotty's `compareCaptured` selects no parameter.
    pub fn is_subtype_uncaptured_in(&mut self, a: TypeId, b: TypeId, vars: &mut dyn TypeVars) -> bool {
        let mark = vars.mark();
        let mut c = Cmp::new(self, vars);
        c.in_args = true;
        let result = c.recur(a, b);
        drop(c);
        if !result {
            vars.rollback(mark);
        }
        result
    }

    fn compare_in(&mut self, a: TypeId, b: TypeId, vars: &mut dyn TypeVars, necessary: bool) -> bool {
        let mark = vars.mark();
        let saved = vars.set_necessary(necessary);
        let mut c = Cmp::new(self, vars);
        c.necessary = necessary;
        let result = c.recur(a, b);
        drop(c);
        vars.set_necessary(saved);
        if !result {
            vars.rollback(mark);
        }
        result
    }

    /// Like `is_necessary_subtype_in`, narrowing the GADT bounds of the symbols registered in
    /// the GADT constraint where the comparison needs it (dotty's comparison in
    /// `Mode.GadtConstraintInference`); a failed comparison leaves `vars` and the GADT constraint
    /// as they were.
    pub fn constrain_gadt_in(&mut self, a: TypeId, b: TypeId, vars: &mut dyn TypeVars) -> bool {
        let (mark, gadt_mark) = (vars.mark(), self.gadt().mark());
        let inferring = std::mem::replace(&mut self.gadt_mut().inferring, true);
        let saved = vars.set_necessary(true);
        let mut c = Cmp::new(self, vars);
        c.necessary = true;
        let result = c.recur(a, b);
        drop(c);
        vars.set_necessary(saved);
        self.gadt_mut().inferring = inferring;
        if !result {
            vars.rollback(mark);
            self.gadt_mut().rollback(gadt_mark);
        }
        result
    }

    /// Whether `a` and `b` are subtypes of each other under `vars`, unchanged if they are not.
    pub fn is_same_type_in(&mut self, a: TypeId, b: TypeId, vars: &mut dyn TypeVars) -> bool {
        let mark = vars.mark();
        let mut c = Cmp::new(self, vars);
        let result = c.recur(a, b) && c.recur(b, a);
        drop(c);
        if !result {
            vars.rollback(mark);
        }
        result
    }
}

/// How deep a comparison recurses before it watches for a pair it is already comparing.
const WATCH_DEPTH: u32 = 32;
/// How deep a comparison recurses at most; a deeper one fails and sets
/// `Budgets::subtypes_exhausted`.
const MAX_DEPTH: u32 = 256;
/// The refusal of a unit with a comparison nested deeper than `MAX_DEPTH`.
pub const SUBTYPES_TOO_DEEP: &str = "a subtype check nested over its depth budget";

/// A comparison in progress.
pub struct Cmp<'a> {
    pub u: &'a mut Universe,
    pub vars: &'a mut dyn TypeVars,
    frozen: bool,
    /// Whether `either` keeps only necessary constraints.
    necessary: bool,
    /// Whether an abstract type conforms only by both its bounds (dotty's `trustBounds` false).
    untrusted: bool,
    depth: u32,
    pending: FxHashSet<(TypeId, TypeId)>,
    /// Whether atoms computed since this was last cleared depend on the constraint, on symbols
    /// or on the depth they were reached at.
    provisional: bool,
    /// How many more steps computing atoms and `Nothing`-ness may take.
    steps: u32,
    /// What the current walk computing atoms or `Nothing`-ness has found.
    walk: walk::Walk,
    /// How many match type reductions are in progress.
    reductions: u32,
    /// The match types being normalized, outermost first.
    normalizing: Vec<TypeId>,
    /// Whether the comparison narrows the GADT constraint (dotty's `GadtConstraintInference`).
    gadt_mode: bool,
    /// Whether the GADT constraint may only be consulted (dotty's `frozenGadt`).
    frozen_gadt: bool,
    /// Which bounds of an abstract type the current pair was reached through (dotty's `approx`).
    approx: gadt_narrow::Approx,
    /// The legacy match case whose captures the comparison constrains (dotty's `caseLambda`).
    legacy: Option<match_types::CaseLambda>,
    /// The binders of the parameters of the method types whose results are being compared.
    compared_methods: Vec<Binder>,
    /// Whether type parameters fit any type (dotty's `Mode.TypevarsMissContext`).
    assumes_params: bool,
    /// The GADT constraint set aside outside match type reductions (`is_subtype_gadt_unused_in`).
    hidden_gadt: Option<crate::gadt::GadtConstraint>,
    /// Whether the comparison took a step that needs the set aside GADT constraint.
    gadt_needed: bool,
    /// The left-hand type of the outermost comparison or the last fresh one (dotty's `leftRoot`).
    left_root: Option<TypeId>,
    /// Whether the comparison is of parts of type arguments.
    in_args: bool,
}

/// How many steps computing atoms and `Nothing`-ness may take in one comparison.
const MAX_STEPS: u32 = 1_000_000;

impl<'a> Cmp<'a> {
    fn new(u: &'a mut Universe, vars: &'a mut dyn TypeVars) -> Self {
        let inferring = u.gadt().inferring;
        u.profile.counters.subtype_checks += 1;
        Cmp {
            u,
            vars,
            frozen: false,
            necessary: inferring,
            untrusted: false,
            depth: 0,
            pending: FxHashSet::default(),
            provisional: false,
            steps: MAX_STEPS,
            walk: walk::Walk::default(),
            reductions: 0,
            normalizing: Vec::new(),
            gadt_mode: inferring,
            frozen_gadt: false,
            approx: gadt_narrow::Approx::default(),
            legacy: None,
            compared_methods: Vec::new(),
            assumes_params: false,
            hidden_gadt: None,
            gadt_needed: false,
            left_root: None,
            in_args: false,
        }
    }

    /// Whether the comparison may constrain variable `v` (dotty's `canConstrain`).
    fn can_constrain(&self, v: VarId) -> bool {
        !self.frozen() && !(self.frozen_gadt && self.vars.gadt_symbols())
            || self.legacy.as_ref().is_some_and(|l| l.owns(v))
    }

    /// Takes a step of computing atoms or `Nothing`-ness; false if none is left.
    fn step(&mut self) -> bool {
        self.u.budgets.subtype_steps += 1;
        self.steps = self.steps.saturating_sub(1);
        self.steps > 0
    }

    /// Whether the constraint may only be consulted.
    pub fn frozen(&self) -> bool {
        self.frozen || self.vars.frozen()
    }

    /// `a <: b` (dotty's `recur`); a comparison that fails leaves the constraint and the GADT
    /// constraint as they were.
    pub fn recur(&mut self, a: TypeId, b: TypeId) -> bool {
        if a == b {
            return true;
        }
        if self.depth >= MAX_DEPTH {
            self.u.budgets.subtypes_exhausted = true;
            return false;
        }
        if self.depth == 0 {
            self.left_root = Some(a);
        }
        let watched = self.depth >= WATCH_DEPTH;
        if watched && !self.pending.insert((a, b)) {
            return false;
        }
        self.depth += 1;
        let result = self.restored_unless(|c| c.first_try(a, b));
        self.depth -= 1;
        if watched {
            self.pending.remove(&(a, b));
        }
        result
    }

    /// Runs `op`; if it fails, restores the constraint and the GADT constraint it changed.
    pub fn restored_unless(&mut self, op: impl FnOnce(&mut Self) -> bool) -> bool {
        let (mark, gadt_mark) = (self.vars.mark(), self.u.gadt().mark());
        let result = op(self);
        if !result {
            self.vars.rollback(mark);
            self.u.gadt_mut().rollback(gadt_mark);
        }
        result
    }

    /// `a <: b` without extending the constraint.
    pub fn recur_frozen(&mut self, a: TypeId, b: TypeId) -> bool {
        let frozen = std::mem::replace(&mut self.frozen, true);
        let result = self.recur(a, b);
        self.frozen = frozen;
        result
    }
}
