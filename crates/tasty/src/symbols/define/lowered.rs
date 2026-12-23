//! The types, kinds, flags, names and members lowering gives symbols, kept apart from typing's.

use crate::shared_map::{SharedMap, SharedSet};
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

/// The kind, flags and names of a symbol lowering changes in the views it is not in now.
#[derive(Clone, Debug)]
pub struct OtherPhase {
    kind: Kind,
    flags: Flags,
    name: String,
    target: Option<String>,
}

/// What lowering gives symbols apart from typing, and the view the symbols are seen in; a fork
/// copies it as one value.
#[derive(Clone, Default)]
pub struct PhaseViews {
    /// The type lowering gives each symbol whose type it changes, such as a trait constructor
    /// without parameters (dotty's denotation after `Mixin`); other views keep the declared one.
    pub lowered_infos: SharedMap<SymbolId, TypeId>,
    /// The type a member of a quote's local class was pickled with, its spliced types abstract,
    /// which the views of lowering see; typing sees the spliced types (`set_pickled_info`).
    pub pickled_infos: SharedMap<SymbolId, TypeId>,
    /// The kind, flags and name of each symbol whose kind, flags or name lowering changes, such
    /// as a library trait's parameter made its accessor, as typing has them while lowering and
    /// the reverse.
    pub other_phase: SharedMap<SymbolId, OtherPhase>,
    /// Which types, kinds, flags and members the symbols have.
    pub view: SymbolView,
    /// The class and package members entered in the `Transforms` view or later.
    pub transformed: SharedSet<SymbolId>,
    /// The declarations with the transforms' members of each owner they are hidden from while
    /// typing.
    pub typer_hidden: SharedMap<SymbolId, Vec<SymbolId>>,
    /// The owners lifted local classes had before lifting.
    pub owners_before_lifting: SharedMap<SymbolId, SymbolId>,
    /// The methods lifted out of terms into classes.
    pub lifted: SharedSet<SymbolId>,
}

impl Universe {
    /// Gives `sym` type `info` from the `Mixin` view on; earlier views keep its declared type.
    pub fn set_lowered_info(&mut self, sym: SymbolId, info: TypeId) {
        let phases = &mut self.phases;
        if phases.lowered_infos.insert(sym, info) != Some(info) && phases.view == SymbolView::Mixin {
            self.changed();
        }
    }

    /// Gives `sym` type `info` in the views of lowering, until lowering sets another; typing keeps
    /// its own (dotty's info of a member `spliceTypes` keeps).
    pub fn set_pickled_info(&mut self, sym: SymbolId, info: TypeId) {
        let phases = &mut self.phases;
        if phases.pickled_infos.insert(sym, info) != Some(info) && phases.view != SymbolView::Typer {
            self.changed();
        }
    }

    /// The type `set_pickled_info` gave `sym`.
    pub fn pickled_info(&self, sym: SymbolId) -> Option<TypeId> {
        self.phases.pickled_infos.get(&sym).copied()
    }

    /// Gives `sym` kind `kind` and flags `flags` while lowering; typing keeps its own.
    pub fn set_lowered_kind(&mut self, sym: SymbolId, kind: Kind, flags: Flags) {
        self.keep_typed(sym);
        let s = self.symbols.get_mut(sym);
        s.kind = kind;
        s.flags = flags;
        self.lowered_changed(sym);
    }

    /// Gives `sym` name `name` while lowering; typing keeps its own.
    pub fn set_lowered_name(&mut self, sym: SymbolId, name: &str) {
        self.keep_typed(sym);
        self.symbols.get_mut(sym).name = name.to_owned();
        self.lowered_changed(sym);
    }

    /// Gives `sym`, which has a run-time name (`@targetName`), the run-time name `target` while
    /// lowering; typing keeps its own.
    pub fn set_lowered_target(&mut self, sym: SymbolId, target: &str) {
        self.keep_typed(sym);
        self.symbols.get_mut(sym).target = Some(target.to_owned());
        self.lowered_changed(sym);
    }

    /// Records the kind, flags and names `sym` has while typing, unless lowering changed it before.
    fn keep_typed(&mut self, sym: SymbolId) {
        assert_ne!(self.phases.view, SymbolView::Typer, "a lowered symbol changed outside lowering");
        let s = self.symbol(sym);
        let (name, target) = (s.name.clone(), s.target.clone());
        let typed = OtherPhase { kind: s.kind, flags: s.flags, name, target };
        self.phases.other_phase.get_or_insert_with(sym, || typed);
    }

    /// Drops what is known about the members of `sym`'s owner.
    fn lowered_changed(&mut self, sym: SymbolId) {
        match self.symbol(sym).owner {
            Some(owner) => self.decls_changed(owner),
            None => self.changed(),
        }
    }

    /// Gives the symbols the types, kinds, flags and members of `view`; returns the view they had.
    pub fn set_view(&mut self, view: SymbolView) -> SymbolView {
        let before = std::mem::replace(&mut self.phases.view, view);
        if (before == SymbolView::Typer) != (view == SymbolView::Typer) {
            self.swap_other_phase();
            match view {
                SymbolView::Typer => self.hide_transformed(),
                _ => self.show_transformed(),
            }
            if !self.phases.pickled_infos.is_empty() {
                self.changed();
            }
        }
        if (before == SymbolView::Mixin) != (view == SymbolView::Mixin)
            && !self.phases.lowered_infos.is_empty()
        {
            self.changed();
        }
        before
    }

    /// Exchanges the kinds, flags and names of the symbols lowering changes with their other
    /// phase's.
    fn swap_other_phase(&mut self) {
        let swapped: Vec<SymbolId> = self.phases.other_phase.keys().copied().collect();
        for sym in swapped {
            let s = self.symbols.get_mut(sym);
            let other = self.phases.other_phase.get_mut(&sym).expect("a symbol lowering changed");
            std::mem::swap(&mut s.kind, &mut other.kind);
            std::mem::swap(&mut s.flags, &mut other.flags);
            std::mem::swap(&mut s.name, &mut other.name);
            std::mem::swap(&mut s.target, &mut other.target);
            if let Some(owner) = self.symbol(sym).owner {
                self.decls_changed(owner);
            }
        }
    }

    /// Takes the members lowering's transforms entered out of their owners' declarations,
    /// keeping the declarations with them for `show_transformed`.
    fn hide_transformed(&mut self) {
        let owners: FxHashSet<SymbolId> =
            self.phases.transformed.iter().filter_map(|&s| self.symbol(s).owner).collect();
        for owner in owners {
            let all = self.symbol(owner).decls.clone();
            let typed: Vec<SymbolId> =
                all.iter().copied().filter(|d| !self.phases.transformed.contains(d)).collect();
            if typed.len() == all.len() {
                continue;
            }
            self.symbols.get_mut(owner).decls = typed;
            self.phases.typer_hidden.insert(owner, all);
            self.decls_changed(owner);
        }
    }

    /// Gives the owners `hide_transformed` changed their declarations back, in their order without
    /// those typing removed since, then those typing entered since.
    fn show_transformed(&mut self) {
        let hidden = std::mem::take(&mut self.phases.typer_hidden);
        for (&owner, all) in hidden.iter() {
            let mut all = all.clone();
            let typed: FxHashSet<SymbolId> = self.symbol(owner).decls.iter().copied().collect();
            all.retain(|d| self.phases.transformed.contains(d) || typed.contains(d));
            let known: FxHashSet<SymbolId> = all.iter().copied().collect();
            all.extend(self.symbol(owner).decls.iter().copied().filter(|d| !known.contains(d)));
            self.symbols.get_mut(owner).decls = all;
            self.decls_changed(owner);
        }
    }
}
