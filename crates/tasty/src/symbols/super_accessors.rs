//! The super accessors of the run's classes, made outside their declarations.

use super::{SymbolId, Universe};

impl Universe {
    /// Records `accessors` as the super accessors of source class `class`, replacing those
    /// recorded before (dotty's `PostTyper` enters them into the class).
    pub fn set_super_accessors(&mut self, class: SymbolId, accessors: Vec<SymbolId>) {
        self.super_accessors.insert(class, accessors);
    }

    /// Lists the super accessors recorded for source class `class`, in the order they were made.
    pub fn super_accessors(&self, class: SymbolId) -> &[SymbolId] {
        self.super_accessors.get(&class).map_or(&[], Vec::as_slice)
    }

    /// Tells whether the super accessors of `class` were recorded, also if it has none: a class
    /// pickled in the run, unlike a copy of one an expansion made.
    pub fn records_super_accessors(&self, class: SymbolId) -> bool {
        self.super_accessors.contains_key(&class)
    }
}
