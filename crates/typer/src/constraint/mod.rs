// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//   compiler/src/dotty/tools/dotc/core/OrderingConstraint.scala
//! The bounds and instances of the type variables of a unit (dotty's `OrderingConstraint`, a
//! variable above another kept as a part of its upper bound's intersection), with an undo log
//! for `either` and failed comparisons and abandoned attempts.

pub(crate) mod attempt;
mod avoid;
mod declared_bounds;
mod direction;
mod lambda_params;
mod levels;
mod ordering;
mod selected;
mod state;
mod unify;
mod valid_bounds;
mod wildcards;

use attempt::Fate;
use declared_bounds::PassedBound;
use levels::At;
pub use levels::Site;
use state::{Change, States};
use tasty::{ANY, Changes, Mark, NOTHING, SymbolId, Type, TypeId, TypeVars, Universe, VarId};
pub use unify::meet;

#[derive(Clone, Copy, PartialEq)]
struct Entry {
    lo: TypeId,
    hi: TypeId,
    instance: Option<TypeId>,
    /// Whether a hard union was added as a lower bound (dotty's hard variable).
    hard: bool,
    /// Whether the lower bound `Nothing` counts as one, also passed on from a variable below (dotty's
    /// `notExactlyNothing` of `IsFullyDefinedAccumulator.improve`).
    bottom_bounded: bool,
    at: At,
    /// The oldest local symbol defined after the variable that a lower bound referred to and
    /// adding it avoided.
    avoided: Option<SymbolId>,
}

#[derive(Default)]
pub struct Constraint {
    vars: Vec<Entry>,
    /// The fate of each variable, not undone by `rollback`.
    fates: Vec<Fate>,
    /// The ids of the pending variables.
    pending: std::collections::BTreeSet<u32>,
    /// The entries changed since a mark, their previous states.
    log: Vec<Change>,
    states: States,
    /// How many satisfiability checks are in progress, one inside another.
    checks: u32,
    /// How many checks the outermost check in progress, or the last one, has started, itself
    /// among them.
    started: u32,
    /// Whether a check failed for being nested `MAX_CHECKS` deep or one of too many, also in an
    /// abandoned attempt.
    exhausted: bool,
    /// Whether a bound is being propagated from another variable.
    propagating: bool,
    /// Whether the comparison in progress keeps only necessary constraints.
    necessary: bool,
    /// The number of variables when each implicit argument search in progress started.
    searches: Vec<usize>,
    /// The tree typed when a lower bound first referred to a local symbol defined after its
    /// variable and could not do without it.
    escaped: Option<avoid::Escape>,
    /// The abstract types and type parameters `avoided` is replacing by a bound, with the variance.
    avoiding: Vec<(SymbolId, i32)>,
    /// Whether avoiding a type led back to a type it was replacing by a bound.
    avoids_cyclic: bool,
    /// The declared bounds of each variable, `Nothing` and `Any` past its end.
    declared: Vec<(TypeId, TypeId)>,
    /// The variables with declared bounds.
    declared_vars: rustc_hash::FxHashSet<u32>,
    /// The first and the last variable made for the clause of type parameters a variable belongs to.
    clauses: rustc_hash::FxHashMap<u32, (VarId, VarId)>,
    /// The older variables that are declared lower bounds of a variable.
    declared_lower_vars: rustc_hash::FxHashMap<u32, Vec<VarId>>,
    /// The earlier variables that are declared upper bounds of a variable.
    declared_upper_vars: rustc_hash::FxHashMap<u32, Vec<VarId>>,
    /// The variables that bound a variable from above because they are declared upper bounds of
    /// another one, instantiated since, that was above it.
    passed_upper_vars: rustc_hash::FxHashMap<u32, Vec<PassedBound>>,
    /// The variables `above_at` made above a variable.
    avoided_above: rustc_hash::FxHashMap<u32, Vec<VarId>>,
    /// The variables that stand for a parameter of a method in its expected result.
    dependents: rustc_hash::FxHashSet<u32>,
    /// The variables of type parameters of Java members bounded by `Object` only, whose declared
    /// upper bound `Any` stands for `FromJavaObject`.
    java_object_bounded: rustc_hash::FxHashSet<u32>,
    /// The type parameter each variable of a method's type parameter stands for.
    origins: rustc_hash::FxHashMap<u32, SymbolId>,
    /// The tree being typed.
    site: levels::Site,
    /// The symbols that count as defined where another symbol was (dotty's `nestingLevel` of an
    /// outer context).
    defined_at: rustc_hash::FxHashMap<SymbolId, SymbolId>,
    /// The nesting of the scope each lifted value was made in.
    lifted: rustc_hash::FxHashMap<SymbolId, u32>,
    /// The type each local class declaring members stands for outside its block (dotty's
    /// `classBound`).
    class_bounds: rustc_hash::FxHashMap<SymbolId, TypeId>,
}

/// How many satisfiability checks may be in progress at once; deeper ones fail.
const MAX_CHECKS: u32 = 32;

/// How many satisfiability checks one outermost check may start, itself among them; more fail.
const MAX_CHECKS_STARTED: u32 = 4096;

/// The refusal of a unit in which a satisfiability check failed for being nested too deeply or
/// one of too many.
pub const CHECKS_TOO_DEEP: &str = "type variable bounds propagated too deeply";

impl Constraint {
    /// Tells whether a check failed for being nested too deeply or one of too many since the last
    /// call, and resets that.
    pub fn take_exhausted(&mut self) -> bool {
        std::mem::take(&mut self.exhausted)
    }

    /// Tells whether a check failed for being nested too deeply or one of too many since the last
    /// `take_exhausted`.
    pub fn is_exhausted(&self) -> bool {
        self.exhausted
    }

    /// A fresh variable without bounds, of any kind until it gets an upper bound other than `Any`.
    pub fn fresh(&mut self, u: &mut Universe) -> TypeId {
        let at = At { born: u.next_symbol(), nesting: self.site.nesting };
        self.fresh_at(u, at)
    }

    /// `fresh` where the variables made `at` were made.
    fn fresh_at(&mut self, u: &mut Universe, at: At) -> TypeId {
        let open = Entry {
            lo: NOTHING,
            hi: ANY,
            instance: None,
            hard: false,
            bottom_bounded: false,
            at,
            avoided: None,
        };
        self.vars.push(open);
        self.fates.push(Fate::Open);
        self.pending.insert(self.vars.len() as u32 - 1);
        u.intern_type(Type::Var(VarId(self.vars.len() as u32 - 1)))
    }

    /// How many variables there are; the ones created later have higher ids.
    pub fn count(&self) -> usize {
        self.vars.len()
    }

    /// Instantiates `v` to `t`.
    pub fn instantiate(&mut self, v: VarId, t: TypeId) {
        let i = v.0 as usize;
        self.log_change(i);
        self.vars[i].instance = Some(t);
        self.pending.remove(&v.0);
    }

    fn set(&mut self, v: VarId, lo: TypeId, hi: TypeId) {
        let i = v.0 as usize;
        self.log_change(i);
        self.vars[i].lo = lo;
        self.vars[i].hi = hi;
    }

    /// Starts an implicit argument search, also one nested in another.
    pub fn enter_search(&mut self) {
        self.searches.push(self.vars.len());
    }

    pub fn leave_search(&mut self) {
        self.searches.pop();
    }

    /// Whether `v` and `w` may be unified: outside searches and in nested ones, in an outermost
    /// search where at least one was made before it.
    fn unifiable(&self, v: VarId, w: VarId) -> bool {
        match self.searches[..] {
            [] => true,
            [m] => (v.0 as usize) < m || (w.0 as usize) < m,
            _ => true,
        }
    }

    /// Whether `v` keeps the unions of its lower bound when instantiated (dotty's `isHard`).
    pub fn is_hard(&self, v: VarId) -> bool {
        self.vars[v.0 as usize].hard
    }

    /// Starts a satisfiability check inside those in progress; false, and the constraint
    /// exhausted, past `MAX_CHECKS` deep or past `MAX_CHECKS_STARTED` in one outermost check.
    fn enter_check(&mut self) -> bool {
        if self.checks == 0 {
            self.started = 0;
        }
        self.started += 1;
        if self.checks >= MAX_CHECKS || self.started > MAX_CHECKS_STARTED {
            self.exhausted = true;
            return false;
        }
        self.checks += 1;
        true
    }

    /// Adds bound `t` to variable `w` that bounds another variable, a lower bound if `lower`
    /// (dotty's propagation along the ordering of variables); false if unsatisfiable.
    fn propagated(&mut self, u: &mut Universe, w: VarId, t: TypeId, lower: bool) -> bool {
        if !self.enter_check() {
            return false;
        }
        let propagating = std::mem::replace(&mut self.propagating, true);
        let ok = if lower { self.add_lower(u, w, t) } else { self.add_upper(u, w, t) };
        self.propagating = propagating;
        self.checks -= 1;
        ok
    }

    /// Whether `lo <: hi` holds, extending the constraint, only necessarily in a necessary
    /// comparison.
    fn satisfiable(&mut self, u: &mut Universe, lo: TypeId, hi: TypeId) -> bool {
        if !self.enter_check() {
            return false;
        }
        let ok = match self.necessary {
            true => u.is_necessary_subtype_in(lo, hi, self),
            false => u.is_subtype_in(lo, hi, self),
        };
        self.checks -= 1;
        ok
    }

    /// Propagates bound `t` of `v`, a lower one if `lower`, to the variable `other` it bounds, if
    /// one, then narrows `v` to `lo` and `hi` as `narrow` does; false and unchanged if either fails.
    fn add_bound(
        &mut self,
        u: &mut Universe,
        v: VarId,
        (t, lower): (TypeId, bool),
        other: TypeId,
        (lo, hi): (TypeId, TypeId),
        checked: TypeId,
    ) -> bool {
        let mark = self.mark();
        let ordered = u.var(other).filter(|&w| lower || !self.is_declared_lower_var(u, v, w));
        let propagated = ordered.is_none_or(|w| match lower {
            true => self.pass_lower(u, v, w, t),
            false => self.propagated(u, w, t, false),
        });
        let ok = propagated && self.narrow(u, v, lo, hi, checked);
        if !ok {
            self.rollback(mark);
        }
        ok
    }

    /// Sets the bounds of `v` to `lo` and `hi` if `checked <: hi` holds then, `checked` being
    /// the part of `lo` to check, added to variable `hi` as its lower bound undealiased if it
    /// has no variables (dotty's `addLess`); instantiates `v` to equal bounds, dealiased, that do
    /// not contain `v` and are neither a bare type constructor nor a variable without instance
    /// (dotty's `addOneBound` and its `tryReplace`).
    fn narrow(&mut self, u: &mut Universe, v: VarId, lo: TypeId, hi: TypeId, checked: TypeId) -> bool {
        if lo == hi {
            let cyclic = u.any_part(lo, &mut |u, part| u.var(part) == Some(v));
            let open = matches!(u.var(lo), Some(w) if self.vars[w.0 as usize].instance.is_none());
            let tycon = matches!(u.sym_of(lo), Some(s) if !u.type_params(s).is_empty());
            if !cyclic && !open && (!tycon || u.gadt().inferring) {
                let lo = u.replacement(lo);
                self.instantiate(v, lo);
                return true;
            }
        }
        let mark = self.mark();
        self.set(v, lo, hi);
        let ok = hi == ANY
            || match u.var(hi) {
                Some(w) if self.vars[w.0 as usize].instance.is_none() && !u.has_var(checked) => {
                    let lo_w = self.vars[w.0 as usize].lo;
                    u.is_subtype(checked, lo_w) || self.propagated(u, w, checked, true)
                }
                _ => {
                    let (declared, rest) = self.split_declared(u, v, checked);
                    declared.into_iter().all(|w| self.below_declared(u, w, hi))
                        && (rest == NOTHING || self.satisfiable(u, rest, hi))
                }
            };
        if !ok {
            self.rollback(mark);
        }
        ok
    }
}

impl TypeVars for Constraint {
    fn instance(&self, v: VarId) -> Option<TypeId> {
        self.vars[v.0 as usize].instance
    }

    fn add_lower(&mut self, u: &mut Universe, v: VarId, lo: TypeId) -> bool {
        let e = self.vars[v.0 as usize];
        if e.instance.is_some() {
            let v = u.intern_type(Type::Var(v));
            return self.satisfiable(u, lo, v);
        }
        if u.var(lo) == Some(v) {
            return true;
        }
        let lo = self.unapplied_nothing(u, lo);
        let lo = self.without_self(u, lo, v, true);
        let widened = u.widen(lo);
        if u.has_var(widened) && self.open_vars_in(u, widened).contains(&v) {
            return false;
        }
        let lo = lambda_params::avoid_lambda_params(u, lo, true).filter(|&t| self.kind_compatible(u, v, t));
        let Some(lo) = lo else { return false };
        let lo = self.without_wildcards(u, lo, e.at);
        let raw = lo;
        self.avoids_cyclic = false;
        let lo = match self.avoided(u, lo, e.at, 1) {
            Some(avoided) => avoided,
            None => {
                let cyclic = self.avoids_cyclic;
                self.escaped.get_or_insert(avoid::Escape { span: self.site.span, cyclic });
                lo
            }
        };
        if lo != raw && !u.is_subtype_untrusted_in(raw, lo, self) {
            let widened = u.widen(raw);
            self.note_avoided(u, v, widened);
        }
        let incoming_union = matches!(u.ty(lo), Type::Or(_, _, false));
        let (lo, unchecked) = if let Some(joined) = u.atoms_lub(e.lo, lo) {
            (joined, lo)
        } else if self.is_below_lower(u, lo, e.lo) {
            (e.lo, e.lo)
        } else if self.is_below_lower(u, e.lo, lo) {
            (lo, lo)
        } else {
            let lub = u.lub(e.lo, lo);
            (lub, lub)
        };
        if self.propagating && lo == e.lo && u.has_var(e.hi) {
            return true;
        }
        if !self.add_bound(u, v, (lo, true), e.hi, (lo, e.hi), unchecked) {
            return false;
        }
        if incoming_union && !self.propagating {
            self.vars[v.0 as usize].hard = true;
        }
        self.pass_bottoms(u, raw, v);
        true
    }

    fn harden(&mut self, v: VarId) {
        let i = v.0 as usize;
        if self.vars[i].instance.is_none() && !self.vars[i].hard && !self.propagating {
            self.log_change(i);
            self.vars[i].hard = true;
        }
    }

    fn add_upper(&mut self, u: &mut Universe, v: VarId, hi: TypeId) -> bool {
        let e = self.vars[v.0 as usize];
        if e.instance.is_some() {
            let v = u.intern_type(Type::Var(v));
            return self.satisfiable(u, v, hi);
        }
        if u.var(hi) == Some(v) || self.is_above_java_object(u, v, hi) {
            return true;
        }
        let hi = lambda_params::avoid_lambda_params(u, hi, false).filter(|&t| self.kind_compatible(u, v, t));
        let Some(hi) = hi else { return false };
        let hi = self.without_wildcards(u, hi, e.at);
        if let Some(w) = u.var(hi)
            && self.unifiable(v, w)
            && self.unify(u, v, w)
        {
            return true;
        }
        let added = hi;
        let frozen = !self.is_open_var(u, hi) && !self.is_open_var(u, e.hi);
        let any = u.defn().any;
        let hi = if e.hi == ANY || u.is_exactly(e.hi, any) {
            hi
        } else if self.is_open_var(u, hi) && !u.has_var(e.hi) && !u.is_subtype(e.hi, hi) {
            u.intern_type(Type::And(e.hi, hi))
        } else if u.is_subtype(e.hi, hi)
            || self.propagating && u.has_var(e.hi) && self.is_bounded_above_by(u, v, hi)
            || frozen && u.is_subtype_frozen_in(e.hi, hi, self)
        {
            e.hi
        } else if u.is_subtype(hi, e.hi) || frozen && u.is_subtype_frozen_in(hi, e.hi, self) {
            hi
        } else if u.gadt().inferring {
            u.glb_in(e.hi, hi, self)
        } else {
            u.glb(e.hi, hi)
        };
        let implied = hi == e.hi && u.has_var(hi) && !self.is_open_var(u, added);
        if implied && self.propagating && self.is_own_bound(u, v, added) {
            return true;
        }
        let mark = self.mark();
        let ok = (implied && self.propagating || self.add_bound(u, v, (hi, false), e.lo, (e.lo, hi), e.lo))
            && (!implied || self.satisfiable(u, e.lo, added))
            && self.below_upper(u, v, added)
            && self.below_upper_types(u, v, added)
            && self.above_lower_types(u, v, added);
        if !ok {
            self.rollback(mark);
            return false;
        }
        self.pass_bottom(u, v, added);
        true
    }

    fn bounds(&self, v: VarId) -> (TypeId, TypeId) {
        let e = self.vars[v.0 as usize];
        (e.lo, e.hi)
    }

    fn type_bound_above(&self, u: &Universe, v: VarId) -> Vec<TypeId> {
        self.upper_types(u, v)
    }

    fn is_ordered_below(&self, u: &Universe, v: VarId, w: VarId) -> bool {
        self.is_less(u, v, w)
    }

    fn declared_hi(&self, v: VarId) -> TypeId {
        self.declared_upper(v).unwrap_or(ANY)
    }

    fn frozen(&self) -> bool {
        false
    }

    fn uncaptured_in_args(&self) -> bool {
        true
    }

    fn mark(&self) -> Mark {
        Mark(self.log.len())
    }

    fn rollback(&mut self, m: Mark) {
        while self.log.len() > m.0 {
            let Change { var: i, before: e, .. } = self.log.pop().expect("a logged entry");
            let instantiated = self.vars[i].instance.is_some();
            self.vars[i] = e;
            if instantiated != e.instance.is_some() {
                self.sync_pending(i);
            }
        }
    }

    fn changes_since(&self, m: Mark) -> Changes {
        let mut before: Vec<(usize, Entry)> = Vec::new();
        for &Change { var: i, before: e, .. } in &self.log[m.0..] {
            if !before.iter().any(|&(j, _)| j == i) {
                before.push((i, e));
            }
        }
        let now: Vec<(usize, Entry)> =
            before.into_iter().filter(|&(i, e)| self.vars[i] != e).map(|(i, _)| (i, self.vars[i])).collect();
        Changes { vars: now.iter().map(|&(i, _)| VarId(i as u32)).collect(), redo: Box::new(now) }
    }

    fn set_necessary(&mut self, necessary: bool) -> bool {
        std::mem::replace(&mut self.necessary, necessary)
    }

    fn redo(&mut self, changes: Changes) {
        let Ok(entries) = changes.redo.downcast::<Vec<(usize, Entry)>>() else {
            unreachable!("changes of this constraint")
        };
        for (i, e) in *entries {
            self.log_change(i);
            self.vars[i] = e;
            self.sync_pending(i);
        }
    }
}
