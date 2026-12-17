//! The values the run's trees use as paths, which dotty's `realizability` flags
//! `StableRealizable`.

use super::{SymbolId, Universe};
use crate::shared_map::SharedSet;

/// The values and parameters the run's trees use as paths, and whether trees of the run went
/// untyped.
#[derive(Clone, Default)]
pub struct StablePaths {
    used: SharedSet<SymbolId>,
    partial: bool,
}

impl Universe {
    /// Records that a tree of the run uses value or parameter `s` as a realizable path: an import
    /// or export prefix, the prefix of a type selection `s.T` or a singleton type `s.type`.
    pub fn note_stable_path(&mut self, s: SymbolId) {
        self.stable_paths.used.insert(s);
    }

    /// Tells whether a tree of the run uses `s` as a realizable path (`note_stable_path`).
    pub fn is_used_as_path(&self, s: SymbolId) -> bool {
        self.stable_paths.used.contains(&s)
    }

    /// Records that the bodies of some source files of the run go untyped, so that a value may be
    /// used as a path where the run does not see it.
    pub fn set_paths_partial(&mut self) {
        self.stable_paths.partial = true;
    }

    /// Tells whether the bodies of some source files of the run go untyped (`set_paths_partial`).
    pub fn paths_partial(&self) -> bool {
        self.stable_paths.partial
    }
}
