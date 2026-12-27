// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/GadtConstraint.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The GADT bounds in force: set by the cases being typed, undone for a definition typed ahead
//! outside them.

use super::Typer;
use super::type_ops::TypeOps;
use crate::ctx::{LevelId, Levels};
use crate::tpd::TNodeId;
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::{GadtChanges, GadtConstraint, Mark, SymbolId, Type, TypeId, Universe};

/// Holds what the cases being typed know of the type parameters their patterns narrow: in
/// `def f[T](b: Box[T]): T = b match { case IntBox(i) => i }` the case knows `T = Int` (dotty's
/// GADT constraint in the `Context`), kept in the universe's GADT constraint and rolled back on
/// leaving the case (ADR 0114, 0119).
#[derive(Default)]
pub struct Gadt {
    /// The cases and method bodies being typed that add to the GADT constraint, from the outermost.
    pub open: Vec<OpenScope>,
    /// The GADT constraints checks replaced for their time by one that knows less, the constraint in
    /// force before them first.
    pub hidden: Vec<GadtConstraint>,
    /// How many definitions typed ahead have GADT bounds undone.
    suspended: usize,
    /// The pattern-bound types of the cases being typed.
    pub bound: Vec<SymbolId>,
    /// How many cases are being typed.
    pub cases: u32,
    /// The owners given to the functions of polymorphic function values, whose type parameters
    /// a case inside them may narrow, by the symbol each value is typed in.
    pub poly_owners: FxHashMap<SymbolId, Vec<SymbolId>>,
    /// The methods and closures whose body gives them their result type.
    pub inferred: FxHashSet<SymbolId>,
    /// The GADT constraint each typed case's body ends under, by the case's pattern; none if it
    /// narrows nothing (dotty's `InferredGadtConstraints`).
    pub typed_cases: FxHashMap<TNodeId, Option<GadtChanges>>,
    /// Whether a pattern type constrains the variant arguments of its base types too (dotty's
    /// `forceInvariantRefinement`).
    pub force_invariant_refinement: bool,
}

/// The state of `Gadt` before a case or a method body, restored after it.
pub struct ScopeMark {
    store: Mark,
    bound: usize,
    open: usize,
    cases: u32,
}

/// A case or method body being typed that adds to the GADT constraint.
pub struct OpenScope {
    pub level: LevelId,
    /// The constraint's mark at its start.
    pub mark: Mark,
    /// The method whose body it is.
    pub body: Option<SymbolId>,
}

/// The GADT constraint before the bounds of cases were undone for a definition typed ahead, which
/// is restored after it with its log, so that the marks taken before stay valid.
pub struct Suspended {
    whole: Option<GadtConstraint>,
    /// Whether bounds in force were undone.
    undone: bool,
    hidden: Vec<GadtConstraint>,
    /// The scopes that do not enclose the definition.
    open: Vec<OpenScope>,
    cases: u32,
}

impl Typer<'_> {
    /// Runs `f` as the typing of a case and restores the bounds its pattern narrows after it.
    pub fn in_gadt_case<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let mark = self.gadt.enter(self.u);
        self.gadt.cases += 1;
        let result = f(self);
        self.gadt.leave(self.u, mark);
        result
    }

    /// Runs `f` as the typing ahead of a definition at `level`: without the bounds of the cases
    /// that do not enclose it, and narrowing nothing outside a case of its own (dotty's completer
    /// context).
    pub fn outside_gadt_cases<R>(&mut self, level: LevelId, f: impl FnOnce(&mut Self) -> R) -> R {
        let suspended = self.gadt.suspend(self.u, &self.levels, level);
        let result = f(self);
        self.gadt.resume(self.u, suspended);
        result
    }
}

impl Gadt {
    /// Marks the state before the typing of a case or a method body.
    pub fn enter(&self, u: &Universe) -> ScopeMark {
        let (store, bound, open) = (u.gadt().mark(), self.bound.len(), self.open.len());
        ScopeMark { store, bound, open, cases: self.cases }
    }

    /// Leaves the case or method body entered at `mark`, giving the types it registered or
    /// narrowed their bounds before.
    pub fn leave(&mut self, u: &mut Universe, mark: ScopeMark) {
        self.cases = mark.cases;
        self.bound.truncate(mark.bound);
        self.open.truncate(mark.open);
        u.gadt_mut().rollback(mark.store);
    }

    /// Undoes, for a definition typed ahead at `level`, the bounds of the cases and method bodies
    /// that do not enclose it.
    pub fn suspend(&mut self, u: &mut Universe, levels: &Levels, level: LevelId) -> Suspended {
        let hidden = std::mem::take(&mut self.hidden);
        let first = self.open.iter().position(|o| !encloses(levels, o.level, level));
        let open = first.map(|i| self.open.split_off(i)).unwrap_or_default();
        let known = hidden.first().unwrap_or(u.gadt());
        let mark = open.first().map_or(known.mark(), |o| o.mark);
        let undone = known.mark().0 > mark.0;
        let whole = (undone || !hidden.is_empty()).then(|| match hidden.first().cloned() {
            Some(known) => std::mem::replace(u.gadt_mut(), known),
            None => u.gadt().clone(),
        });
        u.gadt_mut().rollback(mark);
        self.suspended += usize::from(undone);
        Suspended { whole, undone, hidden, open, cases: std::mem::replace(&mut self.cases, 0) }
    }

    /// Restores the bounds `suspend` undid.
    pub fn resume(&mut self, u: &mut Universe, suspended: Suspended) {
        self.cases = suspended.cases;
        self.hidden = suspended.hidden;
        self.open.extend(suspended.open);
        self.suspended -= usize::from(suspended.undone);
        if let Some(whole) = suspended.whole {
            *u.gadt_mut() = whole;
        }
    }

    /// Records `level` as the scope of the case or of the body of method `body` being typed,
    /// before it adds to the constraint.
    pub fn open_at(&mut self, u: &Universe, level: LevelId, body: Option<SymbolId>) {
        self.open.push(OpenScope { level, mark: u.gadt().mark(), body });
    }

    /// Adds the types a pattern binds, `syms`, to those a case may narrow.
    pub fn bind(&mut self, syms: &[SymbolId]) {
        if self.cases > 0 {
            self.bound.extend(syms);
        }
    }

    /// Gives the pattern-bound types from the `first`th on their GADT bounds as infos, an alias
    /// for one made equal to a type (dotty's `indexPattern`).
    pub fn index_binds(&self, u: &mut Universe, first: usize) {
        for &s in &self.bound[first..] {
            let Some((lo, hi)) = u.gadt_full_bounds(s) else { continue };
            let info = match u.gadt().entry(s).and_then(|e| e.instance) {
                Some(i) => Type::Alias(i),
                None => Type::Bounds(lo, hi),
            };
            let info = u.intern_type(info);
            u.set_info(s, info);
        }
    }

    /// Records the GADT constraint at the end of the body of the case with pattern `pat`, if it
    /// narrows a bound.
    pub fn record_case(&mut self, u: &Universe, pat: TNodeId) {
        let gadt = u.gadt();
        let state = gadt.changes_since(Mark(0)).filter(|_| gadt.is_narrowing());
        self.typed_cases.insert(pat, state);
    }

    /// Narrows `s` to `bounds` while the case is typed.
    pub fn narrow(&mut self, u: &mut Universe, s: SymbolId, (lo, hi): (TypeId, TypeId)) {
        u.set_gadt_bounds(s, Some((lo, hi)));
    }

    /// Undoes the GADT constraint's changes after `mark` and gives them for `redo`.
    pub fn undo_since(&mut self, u: &mut Universe, mark: Mark) -> Option<GadtChanges> {
        let changes = u.gadt().changes_since(mark);
        u.gadt_mut().rollback(mark);
        changes
    }

    /// Tells whether `a` conforms to `b` against an empty GADT constraint, constraining type
    /// variables.
    pub fn conforms_without(&self, ops: &mut TypeOps, a: TypeId, b: TypeId) -> bool {
        let gadt = std::mem::take(ops.u.gadt_mut());
        let ok = ops.conforms(a, b);
        *ops.u.gadt_mut() = gadt;
        ok
    }

    /// Tells whether GADT bounds are in force, also those undone for a definition typed ahead.
    pub fn narrowing(&self, u: &Universe) -> bool {
        u.has_gadt_bounds() || self.suspended > 0
    }

    /// Tells whether types may conform by the GADT constraint that do not without it: a bound is
    /// narrowed or the declared bounds relate two types.
    pub fn adds_conformance(&self, u: &Universe) -> bool {
        self.narrowing(u) || u.gadt().relates_types()
    }
}

/// Tells whether scope level `case` is `level` or encloses it.
fn encloses(levels: &Levels, case: LevelId, level: LevelId) -> bool {
    let mut l = Some(level);
    while let Some(i) = l {
        if i == case {
            return true;
        }
        l = levels.outer(i);
    }
    false
}
