// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreePickler.scala
//! `SHAREDtype`: the types pickled before, keyed by what tells dotty's types apart.

use super::{Refusal, TreePickler};
use crate::tpd::TNodeId;
use tasty::tags::*;
use tasty::write::Addr;
use tasty::{Binder, Kind, NameId, SymbolId, Type, TypeId};

/// The key byte of a reference by name, told from a reference to a symbol (dotty's designators).
pub const BY_NAME: u8 = 0;

/// The key byte of a package as TASTy refers to it, told from the package of a path in source
/// (dotty's `TermRef` of a package symbol from its owner's `this`).
pub const LIBRARY_PACKAGE: u8 = 1;

impl TreePickler<'_> {
    /// Type `t`, a `SHAREDtype` if pickled before; `rich` admits method types.
    pub fn ty(&mut self, t: TypeId, rich: bool) -> Result<(), Refusal> {
        if let Type::Skolem(_, info) = *self.u.ty(t) {
            if self.keying {
                self.buf.buf.write_bytes(&skolem_key(t));
                return Ok(());
            }
            if self.is_shared(skolem_key(t)) {
                return Ok(());
            }
            return self.ty(info, rich);
        }
        let at = self.buf.buf.current_addr();
        if !self.keying {
            let key = self.key(t, rich)?;
            if self.is_shared(key) {
                return Ok(());
            }
        }
        self.new_type(t, rich, at)
    }

    /// What identifies type `t` as dotty shares types: its bytes without sharing, the `this` of a
    /// package told from the package's reference, definitions and names by identity; inside a
    /// super accessor's parameter or result, its member's annotation trees too.
    fn key(&mut self, t: TypeId, rich: bool) -> Result<Vec<u8>, Refusal> {
        let own_tree = self.tpt_annotation(t).is_some() || self.accessor_seen.is_some() || self.tasty_this;
        if let Some(k) = self.keys.get(&t).filter(|_| !own_tree) {
            return Ok(k.clone());
        }
        let (buf, binders) = (std::mem::take(&mut self.buf), self.binders.clone());
        (self.keying, self.keyed_by_place, self.keyed_by_tpt) = (true, false, false);
        self.key_binders.clear();
        let inside = std::mem::take(&mut self.inside);
        let pickled = self.new_type(t, rich, Addr(0));
        self.inside = inside;
        self.keying = false;
        let scratch = std::mem::replace(&mut self.buf, buf);
        self.binders = binders;
        pickled?;
        if !own_tree && !self.keyed_by_place {
            self.keys.insert(t, scratch.buf.bytes.clone());
            for binder in std::mem::take(&mut self.key_binders) {
                self.binder_keyed.entry(binder).or_default().push(t);
            }
            if self.keyed_by_tpt {
                self.tpt_keyed.push(t);
            }
        }
        Ok(scratch.buf.bytes)
    }

    /// Pickles `pickle`, the type `binder` at `at`, whose references to the binder name `at`; those
    /// after it in an enclosing type of the same binder, as a type lambda with one of itself
    /// substituted, name the enclosing type's address again.
    pub fn within_binder(
        &mut self,
        binder: Binder,
        at: Addr,
        pickle: &mut dyn FnMut(&mut Self) -> Result<(), Refusal>,
    ) -> Result<(), Refusal> {
        self.drop_keys_of(binder);
        let outer = self.binders.insert(binder, at);
        self.inside.push(binder);
        let pickled = pickle(self);
        self.inside.pop();
        if let Some(outer) = outer {
            self.binders.insert(binder, outer);
        }
        self.drop_keys_of(binder);
        pickled
    }

    /// Drops the keys of the types that refer to `binder` outside their own type: they hold its
    /// address, or its parameters' definitions.
    fn drop_keys_of(&mut self, binder: Binder) {
        if !self.keying {
            for t in self.binder_keyed.remove(&binder).unwrap_or_default() {
                self.keys.remove(&t);
            }
        }
    }

    /// Notes that the type keyed, if any, refers to `binder`.
    pub fn note_binder(&mut self, binder: Binder) {
        if self.keying && !self.inside.contains(&binder) && !self.key_binders.contains(&binder) {
            self.key_binders.push(binder);
        }
    }

    /// Tells the type keyed by the type tree pickled: a type dotty builds anew for each tree.
    pub fn key_by_place(&mut self) {
        self.keyed_by_place = true;
        if self.keying {
            let place = self.type_tree.map_or(u32::MAX, |t| t.index() as u32);
            self.buf.buf.write_bytes(&place.to_le_bytes());
        }
    }

    /// Makes later occurrences of type `t` share the tree at the current address.
    pub fn share_here(&mut self, t: TypeId) -> Result<(), Refusal> {
        let key = self.key(t, false)?;
        self.types.insert(key, self.buf.buf.current_addr());
        Ok(())
    }

    /// The `this` of package `p`, a `SHAREDtype` if pickled before (dotty's `ThisType` case).
    pub fn package_this(&mut self, p: SymbolId) {
        if self.keying || !self.is_shared(this_key(p)) {
            self.new_package_this(p);
        }
    }

    /// The `this` of package `p` in a type; in a path read from TASTy, the empty
    /// package's keyed apart from its class's own `this` (dotty's `ThisType` of the
    /// `TYPEREFpkg` read, not its package class's `thisType`).
    pub fn tasty_package_this(&mut self, p: SymbolId) {
        if self.keying && self.tasty_this && p == self.u.root() {
            self.buf.buf.write_bytes(&[TYPEREFpkg]);
        }
        self.new_package_this(p);
    }

    /// Pickles path `tpe` of tree `id`, a tree read from TASTy if its span is in a library.
    pub fn path_type(&mut self, id: TNodeId, tpe: TypeId) -> Result<(), Refusal> {
        let span = self.tpd.span(id).without_inlined_call();
        self.tasty_this = span.is_in_other_source();
        let pickled = self.ty(tpe, false);
        self.tasty_this = false;
        pickled
    }

    /// The `this` of package `p`, not shared.
    pub fn new_package_this(&mut self, p: SymbolId) {
        if self.keying {
            return self.buf.buf.write_bytes(&this_key(p));
        }
        if p == self.u.root() {
            self.byte(THIS);
            self.byte(TYPEREFpkg);
        } else {
            self.byte(TERMREFpkg);
        }
        self.package_name(p);
    }

    /// Writes the type reference of package `p`, a `SHAREDtype` if pickled before.
    pub fn package_type_ref(&mut self, p: SymbolId) {
        let key = [&[TYPEREFpkg][..], &p.0.to_le_bytes()].concat();
        if self.keying {
            return self.buf.buf.write_bytes(&key);
        }
        if !self.is_shared(key) {
            self.byte(TYPEREFpkg);
            self.package_name(p);
        }
    }

    /// Whether `prefix.name` is a package, a term `TASTy` or a source path selects.
    pub fn is_package_path(&mut self, prefix: TypeId, name: NameId) -> bool {
        (self.u.resolve(prefix, name, false)).is_some_and(|s| self.u.symbol(s).kind == Kind::Package)
    }

    /// Whether `t` is a path selecting a package, a prefix whose members dotty refers to by name
    /// as through the package.
    pub fn is_package_ref(&mut self, t: TypeId) -> bool {
        match *self.u.ty(t) {
            Type::TermRef(prefix, name) => self.is_package_path(prefix, name),
            _ => false,
        }
    }

    /// Writes a `SHAREDtype` if `key` was pickled before, else records it at the current address.
    fn is_shared(&mut self, key: Vec<u8>) -> bool {
        match self.types.get(&key) {
            Some(&at) => {
                self.byte(SHAREDtype);
                self.buf.write_ref(at);
                true
            }
            None => {
                self.types.insert(key, self.buf.buf.current_addr());
                false
            }
        }
    }
}

/// What identifies skolem `t`, pickled as its info but shared by identity (dotty's
/// `SkolemType` case).
fn skolem_key(t: TypeId) -> Vec<u8> {
    [&[SHAREDtype][..], &t.0.to_le_bytes()].concat()
}

/// What identifies the `this` of package `p`, told from the package's reference.
fn this_key(p: SymbolId) -> Vec<u8> {
    [&[THIS, TERMREFpkg][..], &p.0.to_le_bytes()].concat()
}
