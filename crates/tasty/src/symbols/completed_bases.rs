//! The classes whose base classes the typer completed.

use super::{Kind, SymbolId, Universe};

impl Universe {
    /// Tells whether `mark_bases_completed` recorded class `c` and nothing its base classes come
    /// from changed since.
    pub fn bases_completed(&self, c: SymbolId) -> bool {
        self.bases_completed.contains(&c)
    }

    /// Records that nothing is left to complete for the base classes of `c`, found to be `bases`,
    /// unless they are others now. Forgotten once a class gets parents, a type member another
    /// info, or a package a source or Java definition, as the `Fac` a parent `Fac.Delegate` names.
    pub fn mark_bases_completed(&mut self, c: SymbolId, bases: &[SymbolId]) {
        if self.linearizations.get(&c).is_some_and(|l| l == bases) {
            self.bases_completed.insert(c);
        }
    }

    /// Drops the linearizations and what was recorded of the classes in them.
    pub fn drop_linearizations(&mut self) {
        self.linearizations.clear();
        self.bases_completed.clear();
    }

    /// Forgets the classes with completed base classes if `owner`, whose declarations change, is a
    /// package, whose members the parents of classes may name.
    pub fn forget_completed_bases(&mut self, owner: SymbolId) {
        if self.symbol(owner).kind == Kind::Package {
            self.bases_completed.clear();
        }
    }
}
