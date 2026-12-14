// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Comparisons of types tried on the constraint alone, which report nothing to undo.

use super::Typer;
use super::type_ops::TypeOps;
use tasty::TypeId;

impl Typer<'_> {
    /// Runs `f` and undoes its changes to the constraint; what it reports stays, and it must
    /// leave the dictionary of by-name implicits as it is.
    pub fn unconstrained<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.constraint.attempt();
        let dictionary = cfg!(debug_assertions).then(|| self.history.snapshot());
        let result = f(self);
        self.constraint.abandon(before);
        debug_assert!(dictionary.is_none_or(|d| !self.history.changed(&d)), "a dictionary changed and kept");
        result
    }

    /// Runs `f` and undoes its changes to the constraint if it gives `None` (dotty's
    /// `rollbackConstraintsUnless`); what it reports stays, and it must then leave the dictionary
    /// of by-name implicits as it is.
    pub fn constraining<T>(&mut self, f: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let before = self.constraint.attempt();
        let dictionary = cfg!(debug_assertions).then(|| self.history.snapshot());
        let result = f(self);
        if result.is_none() {
            self.constraint.abandon(before);
            debug_assert!(
                dictionary.is_none_or(|d| !self.history.changed(&d)),
                "a dictionary changed and kept"
            );
        }
        result
    }

    /// Tells whether `a` conforms to `b`, constraining type variables only if it does.
    pub fn conforms_or_undo(&mut self, a: TypeId, b: TypeId) -> bool {
        self.constraining(|t| t.conforms(a, b).then_some(())).is_some()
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
