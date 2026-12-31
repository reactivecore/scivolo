// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Comparisons of types tried on the constraint alone, which report nothing to undo.

use super::Typer;
use super::implicits::Snapshot;
use super::type_ops::TypeOps;
use tasty::{Mark, TypeId};

impl Typer<'_> {
    /// Runs `f` and undoes its changes to the constraint; what it reports stays, and it must
    /// leave the GADT constraint and the dictionary of by-name implicits as they are.
    pub fn unconstrained<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.constraint.attempt();
        let others = cfg!(debug_assertions).then(|| self.other_parts());
        let result = f(self);
        self.constraint.abandon(before);
        debug_assert!(others.is_none_or(|o| self.kept(&o)), "a trial changed more than the constraint");
        result
    }

    /// Runs `f` and undoes its changes to the constraint if it gives `None` (dotty's
    /// `rollbackConstraintsUnless`); what it reports stays, and it must then leave the GADT
    /// constraint and the dictionary of by-name implicits as they are.
    pub fn constraining<T>(&mut self, f: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let before = self.constraint.attempt();
        let others = cfg!(debug_assertions).then(|| self.other_parts());
        let result = f(self);
        if result.is_none() {
            self.constraint.abandon(before);
            debug_assert!(others.is_none_or(|o| self.kept(&o)), "a trial changed more than the constraint");
        }
        result
    }

    /// Tells whether `a` conforms to `b`, constraining type variables only if it does.
    pub fn conforms_or_undo(&mut self, a: TypeId, b: TypeId) -> bool {
        self.constraining(|t| t.conforms(a, b).then_some(())).is_some()
    }

    /// Tells whether `a` and `b` are the same type, constraining type variables only if they are.
    pub fn same_or_undo(&mut self, a: TypeId, b: TypeId) -> bool {
        self.constraining(|t| (t.conforms(a, b) && t.conforms(b, a)).then_some(())).is_some()
    }

    /// Marks the parts of `TyperMark` that a trial on the constraint alone does not restore.
    fn other_parts(&self) -> (Mark, Snapshot) {
        (self.u.gadt().mark(), self.history.snapshot())
    }

    /// Tells whether the GADT constraint and the dictionary are as `other_parts` marked them.
    fn kept(&self, (gadt, dictionary): &(Mark, Snapshot)) -> bool {
        self.u.gadt().mark().0 == gadt.0 && !self.history.changed(dictionary)
    }
}

impl TypeOps<'_> {
    /// Runs `f` and undoes its changes to the constraint.
    pub fn unconstrained<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.constraint.attempt();
        let result = f(self);
        self.constraint.abandon(before);
        result
    }

    /// Tells whether `a` conforms to `b`, constraining type variables only if it does.
    pub fn conforms_or_undo(&mut self, a: TypeId, b: TypeId) -> bool {
        let before = self.constraint.attempt();
        let conforms = self.conforms(a, b);
        if !conforms {
            self.constraint.abandon(before);
        }
        conforms
    }
}
