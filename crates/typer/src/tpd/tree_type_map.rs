// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeTypeMap.scala

use rustc_hash::FxHashMap;
use tasty::{Kind, Symbol, SymbolId, Type, TypeId, Universe};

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

    /// Renames the members of copied classes selected through a prefix in `t` to their copies.
    pub fn renamed_members(&self, u: &mut Universe, t: TypeId) -> TypeId {
        u.map_type(t, &mut |u, part| match u.sym_ref(part) {
            Some((Some(p), s)) if self.syms.contains_key(&s) => {
                let p = self.renamed_members(u, p);
                Some(u.intern_type(Type::Sym(Some(p), self.syms[&s])))
            }
            _ => None,
        })
    }

    /// Defines fresh symbols as `declared_fresh` does of `s` and, for a method, of its type
    /// parameters, for a class, of its members, recursively, each added to `made` with its
    /// original (dotty's `mapSymbols` of a class); their types are not yet set.
    pub fn declared_fresh_with_members(
        &mut self,
        u: &mut Universe,
        s: SymbolId,
        made: &mut Vec<(SymbolId, SymbolId)>,
    ) {
        made.push((s, self.declared_fresh(u, s)));
        let kind = u.symbol(s).kind;
        if kind == Kind::Def {
            for p in u.type_params(s) {
                if !self.syms.contains_key(&p) {
                    made.push((p, self.declared_fresh(u, p)));
                }
            }
        }
        if kind != Kind::Class {
            return;
        }
        self.classes = true;
        for d in u.symbol(s).decls.clone() {
            if !self.syms.contains_key(&d) {
                self.declared_fresh_with_members(u, d, made);
            }
        }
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
