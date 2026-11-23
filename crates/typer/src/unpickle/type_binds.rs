// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//! The type variables patterns bind (dotty's type `BIND`).

use super::{Refusal, Unpickler};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use tasty::tags::*;
use tasty::{Flags, Kind, NodeId, Symbol, SymbolId, Type};

impl Unpickler<'_> {
    /// Defines the type variables the patterns under `pat` bind, owned by the current owner; for a
    /// definition's body also those an inferred type outside their case refers to, as TASTy before
    /// 3.4 may. One defined before by an enclosing definition is owned by the current owner
    /// instead, so that it ends owned by its closest enclosing definition (dotty's
    /// `OwnerTree.findOwner`).
    pub fn define_type_binds(&mut self, pat: NodeId) {
        self.define_type_bind(pat);
        for c in self.kids(pat) {
            self.define_type_binds(c);
        }
    }

    /// Defines the type variable at `pat` if it is a type `BIND`, or owns it by the current owner
    /// if it was defined by an enclosing one.
    fn define_type_bind(&mut self, pat: NodeId) {
        let k = self.kids(pat);
        let is_type =
            |p: &Self| p.tag(pat) == BIND && matches!(p.tag(p.ast().deref(k[0])), TYPEBOUNDS | TYPEBOUNDStpt);
        if !is_type(self) {
            return;
        }
        if let Some(s) = self.u.defined_at(self.file, pat) {
            self.own_if_closer(s);
            return;
        }
        let s = self.u.define(Symbol {
            name: self.name(pat),
            kind: Kind::Type,
            owner: Some(self.owner),
            flags: Flags::default().with(CASE),
            target: None,
            is_extern: false,
            derived: self.is_derived_name(pat),
            decls: Vec::new(),
            tree: Some((self.file, pat)),
        });
        self.u.unenter(s);
        let info = self.ty(k[0]);
        self.u.set_info(s, info);
    }

    /// Makes the current owner the owner of local `s` if it lies inside `s`'s owner.
    fn own_if_closer(&mut self, s: SymbolId) {
        let owner = self.u.symbol(s).owner;
        let mut enclosing =
            std::iter::successors(self.u.symbol(self.owner).owner, |&o| self.u.symbol(o).owner);
        if enclosing.any(|o| Some(o) == owner) {
            self.u.set_owner(s, self.owner);
        }
    }

    /// `BIND` of a type in a pattern's type tree: the type variable `define_type_binds` defined.
    pub fn type_bind(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let s = self.u.defined_at(self.file, id).ok_or("type binding outside a case read from TASTy")?;
        let k = self.kids(id);
        let info = self.u.info(s);
        let body = match self.tag(k[1]) == IDENTtpt && self.name(k[1]) == nme::WILDCARD {
            true => self.bare(T::TypeTree { inferred: false }, Some(info), None),
            false => self.tpt(k[1])?,
        };
        let name = self.tname(id, true);
        let tpe = self.u.intern_type(Type::Sym(None, s));
        Ok(self.bare(T::Bind { name, body }, Some(tpe), Some(s)))
    }
}
