// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! Objects, their classes and companions: the class of object `C` is `C$`, declared beside it
//! (dotty's `moduleClass`, `sourceModule`, `companionClass`, `companionModule`).

use super::{Kind, SymbolId, Universe};
use crate::shared_map::SharedMap;

/// What the name of an object's class adds to the object's.
const MODULE_CLASS_SUFFIX: &str = "$";

/// Holds the companions made outside their owners' declarations.
#[derive(Clone, Default)]
pub struct MadeCompanions {
    /// The constructor proxy object made for each class outside its owner's declarations.
    constructor_proxies: SharedMap<SymbolId, SymbolId>,
    /// The companion object of each class a block defines beside it, and that class for the
    /// object's class, with the owner of the block.
    block_companions: SharedMap<SymbolId, (SymbolId, SymbolId)>,
    /// The owner of the block of each class and object class a block defines without a companion.
    alone_in_block: SharedMap<SymbolId, SymbolId>,
    /// The object of each object class moved together with its block, outside the declarations of
    /// its owner.
    moved_objects: SharedMap<SymbolId, SymbolId>,
    /// The `apply` methods made for the class of each constructor proxy object.
    proxy_applies: SharedMap<SymbolId, Vec<SymbolId>>,
}

/// The name of the class of object `module`: `C$` for `C`.
pub fn module_class_name(module: &str) -> String {
    format!("{module}{MODULE_CLASS_SUFFIX}")
}

/// The name of the object whose class is named `class`: `C` for `C$`.
pub fn module_name(class: &str) -> Option<&str> {
    class.strip_suffix('$')
}

impl Universe {
    /// The class of object `module`: the one declared beside it, else, or among several of its
    /// name, the class of its type, else none.
    pub fn module_class(&mut self, module: SymbolId) -> Option<SymbolId> {
        let owner = self.symbol(module).owner?;
        let Universe { symbols, types, .. } = self;
        let name = types.intern_joined_name(&symbols.get(module).name, MODULE_CLASS_SUFFIX);
        let beside: Vec<SymbolId> =
            self.decls_named(owner, name).into_iter().filter(|&c| self.is_class(c)).collect();
        if let [c] = beside[..] {
            return Some(c);
        }
        let info = self.info(module);
        self.sym_of(info).filter(|&c| self.is_class(c))
    }

    /// The class of object `module` declared in `owner`.
    pub fn module_class_in(&mut self, owner: SymbolId, module: &str) -> Option<SymbolId> {
        let name = self.types.intern_joined_name(module, MODULE_CLASS_SUFFIX);
        self.decl(owner, name).ok()?.into_iter().find(|&c| self.is_class(c))
    }

    /// The object of module class `c`: among several of its name, the one typed `c`, else none;
    /// for an object its owner does not declare, a local one read from TASTy, the object of its
    /// self type.
    pub fn source_module(&mut self, c: SymbolId) -> Option<SymbolId> {
        let owner = self.symbol(c).owner?;
        let name = module_name(&self.symbol(c).name)?.to_owned();
        let declared = self.decl(owner, &name).unwrap_or_default();
        let found: Vec<SymbolId> = declared.into_iter().filter(|&s| self.is_module(s)).collect();
        let typed_c = |u: &mut Self, s: SymbolId| {
            let info = u.info(s);
            u.sym_of(info) == Some(c)
        };
        match found[..] {
            [s] => Some(s),
            [] => {
                if let Some(&moved) = self.made_companions.moved_objects.get(&c) {
                    return Some(moved);
                }
                let s = self.written_self_type(c).and_then(|t| self.sym_of(t))?;
                (self.is_module(s) && typed_c(self, s)).then_some(s)
            }
            _ => found.into_iter().find(|&s| typed_c(self, s)),
        }
    }

    /// The class whose companion object has module class `c`, defined beside it.
    pub fn companion_class(&mut self, c: SymbolId) -> Option<SymbolId> {
        if let Some(class) = self.block_companion(c) {
            return Some(class);
        }
        if self.is_alone_in_block(c) {
            return None;
        }
        let owner = self.symbol(c).owner?;
        let name = module_name(&self.symbol(c).name)?.to_owned();
        let found = self.decl(owner, &name).ok()?;
        found.into_iter().find(|&s| self.is_class(s) && !self.is_module_class(s) && self.is_co_defined(s, c))
    }

    /// Whether `a` and `b` may be companions: not owned by a package, or both from the library
    /// or both from the sources (dotty's `isCoDefinedWith`, with the library and the sources in
    /// place of its files).
    fn is_co_defined(&self, a: SymbolId, b: SymbolId) -> bool {
        let in_package = self.symbol(a).owner.is_some_and(|o| self.symbol(o).kind == Kind::Package);
        let from_library = |s: SymbolId| {
            self.symbol(s).tree.is_some() || self.is_from_classfile(s) || self.is_library_java_stub(s)
        };
        !in_package || from_library(a) == from_library(b)
    }

    /// The companion object of class `c`, also one renamed while its class keeps `c`'s name.
    pub fn companion_module(&mut self, c: SymbolId) -> Option<SymbolId> {
        if let Some(module) = self.block_companion(c) {
            return Some(module);
        }
        if self.is_alone_in_block(c) {
            return None;
        }
        let owner = self.symbol(c).owner?;
        let name = self.symbol(c).name.clone();
        let named = self.decls_named(owner, &name).into_iter().find(|&s| self.is_module(s));
        if named.is_some() {
            return named;
        }
        let class = self.module_class_in(owner, &name)?;
        let decls = self.decls(owner).unwrap_or_default();
        decls.into_iter().find(|&s| self.is_module(s) && self.module_class(s) == Some(class))
    }

    /// Records object `module` with class `module_class` as the companion of class `class`, all
    /// three defined in one block, where other blocks of the same owner may define their names
    /// too (dotty's `companionNamed` in the context's scope).
    pub fn pair_block_companions(&mut self, class: SymbolId, module: SymbolId, module_class: SymbolId) {
        let Some(owner) = self.symbol(class).owner else { return };
        self.made_companions.block_companions.insert(class, (module, owner));
        self.made_companions.block_companions.insert(module_class, (class, owner));
    }

    /// The companion `pair_block_companions` recorded for class `c` or object class `c`, if any
    /// and both are still declared in the block's owner, not lifted out of it.
    pub fn block_companion(&self, c: SymbolId) -> Option<SymbolId> {
        let (found, owner) = self.made_companions.block_companions.get(&c).copied()?;
        let beside = |s: SymbolId| self.symbol(s).owner == Some(owner);
        (beside(c) && beside(found)).then_some(found)
    }

    /// Records that the block defining class or object class `c` has no companion of it, where
    /// other blocks of the same owner may define one of its name.
    pub fn mark_alone_in_block(&mut self, c: SymbolId) {
        if let Some(owner) = self.symbol(c).owner {
            self.made_companions.alone_in_block.insert(c, owner);
        }
    }

    /// Makes `owner` the owner of `sym`, a definition moved together with its block, which keeps
    /// its companion there, as in `f(b = { enum E { case A }; E.A }, a = 1)`, whose arguments
    /// become values.
    pub fn move_with_block(&mut self, sym: SymbolId, owner: SymbolId) {
        self.set_owner(sym, owner);
        let made = &mut self.made_companions;
        if let Some(&(companion, _)) = made.block_companions.get(&sym) {
            made.block_companions.insert(sym, (companion, owner));
        }
        if made.alone_in_block.contains_key(&sym) {
            made.alone_in_block.insert(sym, owner);
        }
        if self.is_module(sym)
            && let Some(class) = self.module_class(sym)
        {
            self.made_companions.moved_objects.insert(class, sym);
        }
    }

    /// Whether `mark_alone_in_block` recorded `c` and it is still declared in the block's owner.
    fn is_alone_in_block(&self, c: SymbolId) -> bool {
        self.made_companions.alone_in_block.get(&c).is_some_and(|&owner| self.symbol(c).owner == Some(owner))
    }

    /// The constructor proxy object of class `c`, made by `make` on the first call.
    pub fn constructor_proxy(&mut self, c: SymbolId, make: impl FnOnce(&mut Self) -> SymbolId) -> SymbolId {
        if let Some(&m) = self.made_companions.constructor_proxies.get(&c) {
            return m;
        }
        let m = make(self);
        self.made_companions.constructor_proxies.insert(c, m);
        m
    }

    /// The `apply` methods of the class `module_class` of a constructor proxy object, made by
    /// `make` on the first call.
    pub fn proxy_applies(
        &mut self,
        module_class: SymbolId,
        make: impl FnOnce(&mut Self) -> Vec<SymbolId>,
    ) -> Vec<SymbolId> {
        if let Some(applies) = self.made_companions.proxy_applies.get(&module_class) {
            return applies.clone();
        }
        let applies = make(self);
        self.made_companions.proxy_applies.insert(module_class, applies.clone());
        applies
    }
}
