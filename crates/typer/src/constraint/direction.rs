// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//! The declared bounds of variables, the type parameters they stand for, the direction they are instantiated in by them (dotty's
//! `instDirection`) and the kinds they admit.

use super::Constraint;
use tasty::{ANY, Kind, NOTHING, SymbolId, Type, TypeId, TypeVars, Universe, VarId};

impl Constraint {
    /// Records `lo` and `hi` as the declared bounds of `t` if it is a variable.
    pub fn declare(&mut self, u: &Universe, t: TypeId, lo: TypeId, hi: TypeId) {
        if let Some(v) = u.var(t) {
            self.declared.resize(self.vars.len(), (NOTHING, ANY));
            self.declared[v.0 as usize] = (lo, hi);
            self.declared_vars.insert(v.0);
        }
    }

    /// Adds `lo` as the declared lower bound of `v`, whose declared upper bound is set, unchecked
    /// against it and not passed on to the variables above `v`: as `A >: L <: U` for parameters `L`
    /// and `U` of a trait, where `L <: U` holds for no reason in scope, as `L1 >: L <: In1` for a
    /// sibling `In1 <: In` where `L <: In` does not hold, and kept where it is below `Nothing`, as
    /// `A >: P` for `type P <: Nothing` (dotty's `addToConstraint`).
    pub fn add_declared_lower(&mut self, v: VarId, lo: TypeId) {
        let (_, hi) = self.bounds(v);
        self.set(v, lo, hi);
    }

    /// Adds variable `w`, made before the type parameters `v` belongs to, as the lower bound of `v`
    /// that is a type, not an ordering between the two: `w` keeps its upper bound, and a bound
    /// `w` gets later is not propagated to `v` (dotty's `stripParams`, which keeps a `TypeVar` in
    /// a declared bound as `X0 >: T` of `getClass` on `x: T`); false if unsatisfiable.
    pub fn add_declared_lower_var(&mut self, u: &mut Universe, v: VarId, w: VarId) -> bool {
        let lo = u.intern_type(Type::Var(w));
        let added = self.add_lower(u, v, lo);
        if added {
            self.declared_lower_vars.insert((v.0, w.0));
        }
        added
    }

    /// Whether `w` bounds `v` from below as `add_declared_lower_var` added it, not by an ordering.
    pub fn is_declared_lower_var(&self, v: VarId, w: VarId) -> bool {
        self.declared_lower_vars.contains(&(v.0, w.0))
    }

    /// Whether `a <: b` holds for two lower bounds joined, frozen in this constraint if either is a
    /// variable, as `T <: (String, Int)` for `T` bounded by it (dotty's `lub` in `addOneBound`).
    pub fn is_below_lower(&mut self, u: &mut Universe, a: TypeId, b: TypeId) -> bool {
        match u.var(a).is_some() || u.var(b).is_some() {
            true => u.is_subtype_frozen_in(a, b, self),
            false => u.is_subtype(a, b),
        }
    }

    /// Creates a fresh variable whose lower bound `Nothing` counts as one, so that it is
    /// instantiated from below.
    pub fn fresh_bottom_bounded(&mut self, u: &mut Universe) -> TypeId {
        let t = self.fresh(u);
        if let Some(v) = u.var(t) {
            self.bottom_bounded.insert(v.0);
        }
        t
    }

    /// Records that `v` stands for a parameter of a method in its expected result (dotty's
    /// `newDepTypeVar`).
    pub fn mark_dependent(&mut self, v: VarId) {
        self.dependents.insert(v.0);
    }

    /// Tells whether `v` stands for a parameter of a method in its expected result.
    pub fn is_dependent(&self, v: VarId) -> bool {
        self.dependents.contains(&v.0)
    }

    /// Determines whether lower bound `lo` of `v` counts as one: other than exactly `Nothing`, or
    /// `v` made by `fresh_bottom_bounded` (dotty's `hasLowerBound`).
    pub fn has_lower_bound(&self, v: VarId, lo: TypeId) -> bool {
        lo != NOTHING || self.bottom_bounded.contains(&v.0)
    }

    /// The declared lower bound of `v`, `Nothing` if it has none.
    pub fn declared_lower(&self, v: VarId) -> TypeId {
        self.declared.get(v.0 as usize).map_or(NOTHING, |&(lo, _)| lo)
    }

    /// Replaces the upper bound of `v` by `zonked`, the same type with its instantiated variables
    /// replaced by their instances.
    pub fn resolve_upper(&mut self, v: VarId, zonked: TypeId) {
        let (lo, _) = self.bounds(v);
        self.set(v, lo, zonked);
    }

    /// The declared upper bound of `v`, if it has one.
    pub fn declared_upper(&self, v: VarId) -> Option<TypeId> {
        self.declared_vars.contains(&v.0).then(|| self.declared[v.0 as usize].1)
    }

    /// Marks variable `t` as one of a Java type parameter bounded by `Object` only.
    pub fn declare_java_object_bounded(&mut self, u: &Universe, t: TypeId) {
        if let Some(v) = u.var(t) {
            self.java_object_bounded.insert(v.0);
        }
    }

    /// Records that variable `t` stands for type parameter `param` (dotty's `TypeVar.origin`).
    pub fn set_origin(&mut self, u: &Universe, t: TypeId, param: SymbolId) {
        if let Some(v) = u.var(t) {
            self.origins.insert(v.0, param);
        }
    }

    /// The type parameter `v` stands for, if `set_origin` recorded one.
    pub fn origin(&self, v: VarId) -> Option<SymbolId> {
        self.origins.get(&v.0).copied()
    }

    /// Tells whether `v`'s upper bound `Any` stands for `FromJavaObject`, which counts as an upper
    /// bound (dotty's `hasUpperBound`).
    pub fn is_java_object_bounded(&self, v: VarId) -> bool {
        self.java_object_bounded.contains(&v.0)
    }

    /// Determines whether `t` is above `FromJavaObject`, the upper bound of `v`, so that
    /// `v <: t` holds whatever `v`'s lower bound, as `Object` for the `T` of `Optional.of(1)`
    /// (dotty's `isSubTypeWhenFrozen(bounds(tp1).hi, tp2)` of a type parameter `tp1`).
    pub fn is_above_java_object(&self, u: &mut Universe, v: VarId, t: TypeId) -> bool {
        if self.vars[v.0 as usize].hi != ANY || !self.is_java_object_bounded(v) || u.has_var(t) {
            return false;
        }
        let object = u.defn().object;
        let object = u.intern_type(Type::Sym(None, object));
        u.is_subtype(object, t)
    }

    /// 1 (maximize) if `v`'s bounds are narrower than its declared ones only from above, -1
    /// (minimize) if only from below, else 0.
    pub fn direction(&mut self, u: &mut Universe, v: VarId) -> i8 {
        let (lo, hi) = self.bounds(v);
        let (declared_lo, declared_hi) = self.declared.get(v.0 as usize).copied().unwrap_or((NOTHING, ANY));
        let below = !u.is_subtype_frozen_in(lo, declared_lo, self);
        let above = !u.is_subtype_frozen_in(declared_hi, hi, self);
        above as i8 - below as i8
    }

    /// Whether bound `t` may be added to `v`: not a type constructor if `v` is declared with a
    /// first-order upper bound other than `AnyKind` (dotty's `kindCompatible`).
    pub fn kind_compatible(&self, u: &mut Universe, v: VarId, t: TypeId) -> bool {
        if !self.declared_vars.contains(&v.0) {
            return true;
        }
        let hi = u.dealias(self.declared[v.0 as usize].1);
        let any_kind = u.class_symbol(hi) == Some(u.defn().any_kind);
        any_kind || u.lambda(hi).is_some() || !is_constructor(u, t)
    }
}

/// Whether `t` dealiased is a type lambda or an unapplied class or type parameter that takes
/// parameters.
fn is_constructor(u: &mut Universe, t: TypeId) -> bool {
    let t = u.dealias(t);
    match *u.ty(t) {
        Type::Lambda { .. } => true,
        Type::Sym(_, s) if u.symbol(s).kind == Kind::Class => !u.type_params(s).is_empty(),
        Type::Sym(_, s) if u.symbol(s).kind == Kind::TypeParam => {
            let info = u.info(s);
            u.bounds(info).is_some_and(|(_, hi)| u.lambda(hi).is_some())
        }
        _ => false,
    }
}
