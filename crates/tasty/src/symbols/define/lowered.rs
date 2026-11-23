//! The types, kinds and flags lowering gives symbols, kept apart from typing's.

use crate::types::TypeId;
use crate::{Flags, Kind, SymbolId, Universe};

/// Which types, kinds and flags the symbols have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SymbolView {
    /// Those typing gives them.
    #[default]
    Typer,
    /// The kinds and flags lowering gives them, their declared types.
    Lowering,
    /// The kinds, flags and types lowering gives them (dotty's denotations from `Mixin` on).
    Mixin,
}

impl Universe {
    /// Gives `sym` type `info` from the `Mixin` view on; earlier views keep its declared type.
    pub fn set_lowered_info(&mut self, sym: SymbolId, info: TypeId) {
        if self.lowered_infos.insert(sym, info) != Some(info) && self.view == SymbolView::Mixin {
            self.changed();
        }
    }

    /// Gives `sym` kind `kind` and flags `flags` while lowering; typing keeps its own.
    pub fn set_lowered_kind(&mut self, sym: SymbolId, kind: Kind, flags: Flags) {
        assert_ne!(self.view, SymbolView::Typer, "a lowered kind set outside lowering");
        let s = &mut self.symbols[sym.0 as usize];
        let current = (std::mem::replace(&mut s.kind, kind), std::mem::replace(&mut s.flags, flags));
        self.other_phase_kinds.entry(sym).or_insert(current);
        match self.symbol(sym).owner {
            Some(owner) => self.decls_changed(owner),
            None => self.changed(),
        }
    }

    /// Gives the symbols the types, kinds and flags of `view`; returns the view they had.
    pub fn set_view(&mut self, view: SymbolView) -> SymbolView {
        let before = std::mem::replace(&mut self.view, view);
        if (before == SymbolView::Typer) != (view == SymbolView::Typer) {
            self.swap_kinds();
        }
        if (before == SymbolView::Mixin) != (view == SymbolView::Mixin) && !self.lowered_infos.is_empty() {
            self.changed();
        }
        before
    }

    /// Exchanges the kinds and flags of the symbols lowering changes with their other phase's.
    fn swap_kinds(&mut self) {
        let swapped: Vec<SymbolId> = self.other_phase_kinds.keys().copied().collect();
        for sym in swapped {
            let s = &mut self.symbols[sym.0 as usize];
            let other = self.other_phase_kinds[&sym];
            let current = (std::mem::replace(&mut s.kind, other.0), std::mem::replace(&mut s.flags, other.1));
            self.other_phase_kinds.insert(sym, current);
            if let Some(owner) = self.symbol(sym).owner {
                self.decls_changed(owner);
            }
        }
    }
}
