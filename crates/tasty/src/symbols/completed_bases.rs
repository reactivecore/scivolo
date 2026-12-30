//! The linearizations of classes and the classes whose base classes the typer completed.

use super::{Kind, SymbolId, Universe};
use rustc_hash::{FxHashMap, FxHashSet};

/// The linearizations found and what the typer recorded of the classes in them, dropped together.
#[derive(Default)]
pub struct Linearizations {
    /// Each class and its base classes, by the class.
    pub of: FxHashMap<SymbolId, Vec<SymbolId>>,
    /// The classes among them that a source defines and that have no parents yet, by the class,
    /// where there are any.
    pub without_parents: FxHashMap<SymbolId, Vec<SymbolId>>,
    /// The classes the typer has nothing left to complete for the base classes of.
    completed: FxHashSet<SymbolId>,
}

impl Universe {
    /// Tells whether `mark_bases_completed` recorded class `c` and nothing its base classes come
    /// from changed since.
    pub fn bases_completed(&self, c: SymbolId) -> bool {
        self.linearizations.completed.contains(&c)
    }

    /// Tells whether class `c` or one of its base classes is defined by a source and has no parents
    /// yet.
    pub fn has_base_without_parents(&mut self, c: SymbolId) -> bool {
        self.linearization(c);
        self.linearizations.without_parents.contains_key(&c)
    }

    /// Records that nothing is left to complete for the base classes of `c`, found to be `bases`,
    /// unless they are others now. Forgotten once a class gets parents, a type member another
    /// info, or a package a source or Java definition, as the `Fac` a parent `Fac.Delegate` names.
    pub fn mark_bases_completed(&mut self, c: SymbolId, bases: &[SymbolId]) {
        if self.linearizations.of.get(&c).is_some_and(|l| l == bases) {
            self.linearizations.completed.insert(c);
        }
    }

    /// Drops the linearizations and what was recorded of the classes in them.
    pub fn drop_linearizations(&mut self) {
        self.linearizations.of.clear();
        self.linearizations.without_parents.clear();
        self.linearizations.completed.clear();
    }

    /// Forgets the classes with completed base classes if `owner`, whose declarations change, is a
    /// package, whose members the parents of classes may name.
    pub fn forget_completed_bases(&mut self, owner: SymbolId) {
        if self.symbol(owner).kind == Kind::Package {
            self.linearizations.completed.clear();
        }
    }
}
