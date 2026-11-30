//! The types, kinds, flags and members lowering gives symbols, kept apart from typing's.

use crate::types::TypeId;
use crate::{Flags, Kind, SymbolId, Universe};
use rustc_hash::FxHashSet;

/// Which types, kinds, flags and members the symbols have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum SymbolView {
    /// Those typing gives them.
    #[default]
    Typer,
    /// The kinds, flags and members lowering gives them, their declared types.
    Lowering,
    /// As `Lowering`; the class and package members entered from now on are lowering's only
    /// (dotty's phases after `Pickler`, whose members a later REPL input does not see).
    Transforms,
    /// As `Transforms`, with the types lowering gives them (dotty's denotations from `Mixin` on).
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
        let s = self.symbols.get_mut(sym);
        let current = (std::mem::replace(&mut s.kind, kind), std::mem::replace(&mut s.flags, flags));
        self.other_phase_kinds.get_or_insert_with(sym, || current);
        match self.symbol(sym).owner {
            Some(owner) => self.decls_changed(owner),
            None => self.changed(),
        }
    }

    /// Gives the symbols the types, kinds, flags and members of `view`; returns the view they had.
    pub fn set_view(&mut self, view: SymbolView) -> SymbolView {
        let before = std::mem::replace(&mut self.view, view);
        if (before == SymbolView::Typer) != (view == SymbolView::Typer) {
            self.swap_kinds();
            match view {
                SymbolView::Typer => self.hide_transformed(),
                _ => self.show_transformed(),
            }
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
            let s = self.symbols.get_mut(sym);
            let other = self.other_phase_kinds[&sym];
            let current = (std::mem::replace(&mut s.kind, other.0), std::mem::replace(&mut s.flags, other.1));
            self.other_phase_kinds.insert(sym, current);
            if let Some(owner) = self.symbol(sym).owner {
                self.decls_changed(owner);
            }
        }
    }

    /// Takes the members lowering's transforms entered out of their owners' declarations,
    /// keeping the declarations with them for `show_transformed`.
    fn hide_transformed(&mut self) {
        let owners: FxHashSet<SymbolId> =
            self.transformed.iter().filter_map(|&s| self.symbol(s).owner).collect();
        for owner in owners {
            let all = self.symbol(owner).decls.clone();
            let typed: Vec<SymbolId> =
                all.iter().copied().filter(|d| !self.transformed.contains(d)).collect();
            if typed.len() == all.len() {
                continue;
            }
            self.symbols.get_mut(owner).decls = typed;
            self.typer_hidden.insert(owner, all);
            self.decls_changed(owner);
        }
    }

    /// Gives the owners `hide_transformed` changed their declarations back, in their order without
    /// those typing removed since, then those typing entered since.
    fn show_transformed(&mut self) {
        let hidden = std::mem::take(&mut self.typer_hidden);
        for (&owner, all) in hidden.iter() {
            let mut all = all.clone();
            let typed: FxHashSet<SymbolId> = self.symbol(owner).decls.iter().copied().collect();
            all.retain(|d| self.transformed.contains(d) || typed.contains(d));
            let known: FxHashSet<SymbolId> = all.iter().copied().collect();
            all.extend(self.symbol(owner).decls.iter().copied().filter(|d| !known.contains(d)));
            self.symbols.get_mut(owner).decls = all;
            self.decls_changed(owner);
        }
    }
}
