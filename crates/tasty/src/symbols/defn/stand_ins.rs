//! Stand-ins for the well-known symbols the library's sources define, entered before the sources
//! are (ADR 0145).

use crate::symbols::builtin::synthetic;
use crate::symbols::{Kind, SymbolId, Universe};

impl Universe {
    /// Determines the declaration `name` of `kind` of `owner` that is a well-known symbol: the
    /// library's; else, when the sources are the library, a stand-in that the namer replaces by
    /// the sources' definition, as dotty enters the classes of `-sourcepath` before typing them.
    pub fn well_known_member(&mut self, owner: SymbolId, name: &str, kind: Kind) -> Result<SymbolId, String> {
        match self.library_member(owner, name, kind) {
            Err(_) if self.compiles_scala_library() => {
                let s = synthetic(self, owner, name, kind, &[]);
                self.stand_ins.insert(s);
                Ok(s)
            }
            found => found,
        }
    }

    /// Whether `s` is a stand-in for a well-known symbol the sources define.
    pub fn is_stand_in(&self, s: SymbolId) -> bool {
        self.stand_ins.contains(&s)
    }

    /// Names a stand-in the sources have not replaced yet, if any.
    pub fn stand_in_left(&self) -> Option<String> {
        self.stand_ins.iter().map(|&s| self.full_name(s)).min()
    }
}
