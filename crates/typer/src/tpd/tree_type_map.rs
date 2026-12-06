// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeTypeMap.scala

use rustc_hash::FxHashMap;
use tasty::{Symbol, SymbolId, Type, TypeId, Universe};

/// The substitutions of a tree copy: symbols, references, owners (dotty's `TreeTypeMap`).
#[derive(Clone, Default)]
pub struct TreeTypeMap {
    /// The references replaced, by the symbol referred to, with the types replacing them.
    pub refs: FxHashMap<SymbolId, TypeId>,
    /// The local definitions copied, from old symbol to new.
    pub syms: FxHashMap<SymbolId, SymbolId>,
    /// The owner whose definitions get `new_owner` as owner when copied.
    pub old_owner: Option<SymbolId>,
    pub new_owner: Option<SymbolId>,
    /// The classes whose `this` is replaced, with the types replacing them.
    pub this: Vec<(SymbolId, TypeId)>,
    /// Whether references to static members through static prefixes are kept.
    pub stop_at_static: bool,
    /// Whether classes are among the local definitions copied.
    pub classes: bool,
}

impl TreeTypeMap {
    /// Creates the map of a copy whose definitions owned by `from` get owner `to` (dotty's
    /// `changeOwner`).
    pub fn changing_owner(from: SymbolId, to: SymbolId) -> TreeTypeMap {
        TreeTypeMap { old_owner: Some(from), new_owner: Some(to), ..TreeTypeMap::default() }
    }

    /// Defines a fresh symbol of local definition `s`, owned by what replaces its owner, with its
    /// access qualifier mapped, and records it in `syms`; its type is not yet set.
    pub fn declared_fresh(&mut self, u: &mut Universe, s: SymbolId) -> SymbolId {
        let old = u.symbol(s);
        let owner = old.owner.map(|o| match self.syms.get(&o) {
            Some(&n) => n,
            None if Some(o) == self.old_owner => self.new_owner.unwrap_or(o),
            None => o,
        });
        let fresh = Symbol {
            name: old.name.clone(),
            kind: old.kind,
            owner,
            flags: old.flags,
            target: None,
            is_extern: false,
            name_kind: old.name_kind,
            decls: Vec::new(),
            tree: None,
        };
        let n = u.define(fresh);
        self.syms.insert(s, n);
        let within = u.access_qualifier(s).map(|q| self.syms.get(&q).copied().unwrap_or(q));
        u.set_access_qualifier(n, within);
        n
    }

    /// Gives the reference to the fresh symbol that replaces type part `part`, if it refers
    /// without prefix to a copied definition.
    pub fn renamed_ref(&self, u: &mut Universe, part: TypeId) -> Option<TypeId> {
        match *u.ty(part) {
            Type::Sym(None, s) => self.syms.get(&s).map(|&n| u.intern_type(Type::Sym(None, n))),
            _ => None,
        }
    }
}
