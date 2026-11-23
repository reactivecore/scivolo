//! Symbols defined outside TASTy (a script's) and what completes them.

use super::{Flags, Kind, Symbol, SymbolId, Universe};
use crate::tags::PARAMsetter;
use crate::types::TypeId;

impl Universe {
    /// Enters `s` into its owner; `s.tree` is `None` for a symbol without TASTy.
    /// What `changed` drops is dropped when an owner already looked up by name gets a name new
    /// to it, a class member or a symbol without TASTy; the remembered erasures also when any
    /// owner gets a symbol with a run-time name, or one without TASTy other than a method or a
    /// value that is not a class parameter's accessor.
    pub fn define(&mut self, s: Symbol) -> SymbolId {
        let id = SymbolId(self.symbols.len() as u32);
        let (tasty, targeted) = (s.tree.is_some(), s.target.is_some());
        let plain_term = s.kind == Kind::Def || s.kind == Kind::Val && !s.flags.has(PARAMsetter);
        if let Some(o) = s.owner {
            self.symbols[o.0 as usize].decls.push(id);
            if s.kind == Kind::TypeParam {
                self.this_types.remove(&o);
                self.declared_type_params.entry(o).or_default().push(id);
            }
            if targeted {
                self.targeted.insert(o);
            }
            if targeted || !tasty && !plain_term {
                self.drop_erasures();
            }
            if let Some(index) = self.by_name.get_mut(&o) {
                let named = index.entry(self.types.intern_name(&s.name)).or_default();
                let new_name = named.is_empty();
                named.push(id);
                if new_name || !tasty || self.symbols[o.0 as usize].kind == Kind::Class {
                    self.changed();
                }
            }
        }
        if let Some(tree) = s.tree {
            self.by_tree.insert(tree, id);
        }
        self.symbols.push(s);
        id
    }

    /// Makes the definition at `tree` stand for symbol `s` defined at another tree.
    pub fn enter_tree_alias(&mut self, tree: (crate::FileId, crate::NodeId), s: SymbolId) {
        self.by_tree.insert(tree, s);
    }

    /// Drops the name index and `this` type of `owner`, the names a package was found to get from
    /// no class file, and what `changed` drops; takes its type parameters from its declarations
    /// again.
    fn decls_changed(&mut self, owner: SymbolId) {
        self.by_name.remove(&owner);
        if self.symbol(owner).kind == Kind::Package {
            self.class_file_misses.retain(|&(pkg, _)| pkg != owner);
        }
        self.this_types.remove(&owner);
        let params = self.symbol(owner).decls.iter().filter(|&&d| self.symbol(d).kind == Kind::TypeParam);
        self.declared_type_params.insert(owner, params.copied().collect());
        self.changed();
    }

    /// Drops the resolved references and the remembered erasures, and starts a new generation.
    fn changed(&mut self) {
        self.resolved.clear();
        self.drop_erasures();
    }

    /// How often declarations, parents, or set infos and flags changed; results derived from
    /// the universe stay valid while it is the same.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Sets the declared type of `sym`; replacing a different info drops the resolved references,
    /// and the linearizations if `sym` is a type member, which a parent may refer to.
    pub fn set_info(&mut self, sym: SymbolId, info: TypeId) {
        self.nullified_infos.remove(&sym);
        if self.infos.insert(sym, info).is_some_and(|old| old != info) {
            if self.symbol(sym).kind == Kind::Type {
                self.linearizations.clear();
            }
            self.changed();
        }
    }

    /// Gives `sym` type `info` while lowering; typing keeps its declared type.
    pub fn set_lowered_info(&mut self, sym: SymbolId, info: TypeId) {
        if self.lowered_infos.insert(sym, info) != Some(info) && self.lowering {
            self.changed();
        }
    }

    /// Gives `sym` kind `kind` and flags `flags` while lowering; typing keeps its own.
    pub fn set_lowered_kind(&mut self, sym: SymbolId, kind: Kind, flags: Flags) {
        let s = &mut self.symbols[sym.0 as usize];
        let current = (std::mem::replace(&mut s.kind, kind), std::mem::replace(&mut s.flags, flags));
        self.other_phase_kinds.entry(sym).or_insert(current);
        match self.symbol(sym).owner {
            Some(owner) => self.decls_changed(owner),
            None => self.changed(),
        }
    }

    /// Gives the symbols the types, kinds and flags lowering gave them if `on`, else their
    /// declared ones; returns whether they had them before.
    pub fn set_lowering(&mut self, on: bool) -> bool {
        let before = std::mem::replace(&mut self.lowering, on);
        if before == on {
            return before;
        }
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
        if !self.lowered_infos.is_empty() {
            self.changed();
        }
        before
    }

    /// Sets the parents of class `c`; linearizations and resolved references are dropped.
    pub fn set_parents(&mut self, c: SymbolId, parents: Vec<TypeId>) {
        self.parents.insert(c, parents);
        self.linearizations.clear();
        self.changed();
    }

    /// Sets the given self type of class `c`; resolved references are dropped.
    pub fn set_self_type(&mut self, c: SymbolId, self_type: TypeId) {
        self.self_types.insert(c, Some(self_type));
        self.changed();
    }

    /// Sets the flags of `sym`; changed flags drop the resolved references.
    pub fn set_flags(&mut self, sym: SymbolId, flags: Flags) {
        if std::mem::replace(&mut self.symbols[sym.0 as usize].flags, flags) != flags {
            self.changed();
        }
    }

    /// Sets the kind of `sym`, a term defined outside TASTy; drops the resolved references.
    pub fn set_kind(&mut self, sym: SymbolId, kind: Kind) {
        self.symbols[sym.0 as usize].kind = kind;
        match self.symbol(sym).owner {
            Some(owner) => self.decls_changed(owner),
            None => self.changed(),
        }
    }

    /// Makes opaque types defined outside TASTy seen through every prefix if `elided`, else from `this`.
    pub fn elide_opaques(&mut self, elided: bool) {
        if std::mem::replace(&mut self.opaques_elided, elided) != elided {
            self.changed();
        }
    }

    /// Gives `sym`, a symbol defined outside TASTy, the run-time name `target` (`@targetName`).
    pub fn set_target(&mut self, sym: SymbolId, target: &str) {
        self.symbols[sym.0 as usize].target = Some(target.to_owned());
        self.targeted.extend(self.symbols[sym.0 as usize].owner);
        self.drop_erasures();
    }

    /// Determines whether `owner` may declare a symbol with a run-time name (`target`).
    pub fn may_declare_targets(&self, owner: SymbolId) -> bool {
        self.targeted.contains(&owner)
    }

    /// Records whether `sym`, a term defined outside TASTy, is abstract.
    pub fn set_deferred(&mut self, sym: SymbolId, deferred: bool) {
        if deferred {
            self.deferred.insert(sym);
        } else {
            self.deferred.remove(&sym);
        }
    }

    /// Records that class `c`, defined outside TASTy, has initialization code.
    pub fn set_inits(&mut self, c: SymbolId) {
        self.with_inits.insert(c);
    }

    /// Whether `sym` is a method or value defined outside TASTy without a body; `false` for
    /// the library's symbols, whose bodies `body` gives.
    pub fn is_deferred(&self, sym: SymbolId) -> bool {
        self.deferred.contains(&sym)
    }

    /// Removes `sym`, a symbol defined outside TASTy, from the declarations of its owner.
    pub fn unenter(&mut self, sym: SymbolId) {
        if let Some(owner) = self.symbol(sym).owner {
            self.symbols[owner.0 as usize].decls.retain(|&d| d != sym);
            self.decls_changed(owner);
        }
    }

    /// Records that local class `class` was owned by `owner` before it was lifted out of it.
    pub fn set_owner_before_lifting(&mut self, class: SymbolId, owner: SymbolId) {
        self.owners_before_lifting.insert(class, owner);
    }

    /// Determines the owner of `s`, of a lifted local class the one before lifting.
    pub fn owner_before_lifting(&self, s: SymbolId) -> Option<SymbolId> {
        self.owners_before_lifting.get(&s).copied().or(self.symbol(s).owner)
    }

    /// Makes `owner` the owner of `sym`, a local symbol defined outside TASTy, out of its declarations.
    pub fn set_owner(&mut self, sym: SymbolId, owner: SymbolId) {
        self.unenter(sym);
        self.symbols[sym.0 as usize].owner = Some(owner);
        if self.symbols[sym.0 as usize].target.is_some() {
            self.targeted.insert(owner);
        }
        self.changed();
    }

    /// Enters `sym`, a symbol defined outside TASTy, into its owner's declarations.
    pub fn enter(&mut self, sym: SymbolId) {
        if let Some(owner) = self.symbol(sym).owner {
            self.symbols[owner.0 as usize].decls.push(sym);
            self.decls_changed(owner);
        }
    }

    /// Renames `sym`.
    pub fn rename(&mut self, sym: SymbolId, name: &str) {
        self.symbols[sym.0 as usize].name = name.to_owned();
        if let Some(owner) = self.symbol(sym).owner {
            self.decls_changed(owner);
        }
    }
}
