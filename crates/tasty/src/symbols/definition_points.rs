//! Where the sources being typed define their symbols (dotty's `Symbol.coord`).

use super::{SymbolId, Universe};

impl Universe {
    /// Records that the name of `s` is defined at offset `point` of the sources being typed.
    pub fn set_definition_point(&mut self, s: SymbolId, point: u32) {
        self.outside.definition_points.insert(s, point);
    }

    /// Determines the offset in the sources being typed at which `s` is defined; `None` for a
    /// symbol of the class path, of an earlier unit or without a definition of its own.
    pub fn definition_point(&self, s: SymbolId) -> Option<u32> {
        self.outside.definition_points.get(&s).copied()
    }

    /// Drops the recorded offsets, whose sources are typed.
    pub fn clear_definition_points(&mut self) {
        self.outside.definition_points.clear();
    }
}
