// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//! The symbols of definitions read (dotty's `createSymbol` and `indexStats`).

use super::{Refusal, Unpickler};
use tasty::tags::*;
use tasty::{Flags, Kind, NodeId, Symbol, SymbolId, View, view};

impl Unpickler<'_> {
    /// Defines the symbol of the local value or method at `id`, owned by the current owner but
    /// not among its declarations, and those of its parameters; the one defined before if it was
    /// read already.
    pub fn define_local(&mut self, id: NodeId) -> Result<SymbolId, Refusal> {
        self.define_definition(id, self.owner, false)
    }

    /// Defines the symbol of the definition at `id`, owned by `owner` and among its declarations
    /// if `member`: a class with its members, a parameter of a class as its value.
    pub fn define_definition(
        &mut self,
        id: NodeId,
        owner: SymbolId,
        member: bool,
    ) -> Result<SymbolId, Refusal> {
        if let Some(s) = self.u.defined_at(self.file, id) {
            return Ok(s);
        }
        if let View::TypeDef { is_class: true, .. } = view(self.ast(), id) {
            return self.define_class(id, owner, member);
        }
        let s = self.enter_definition(id, owner, member)?;
        self.complete_definition(s)?;
        Ok(s)
    }

    /// Defines the symbol of the definition at `id`, not a class, and those of its parameters,
    /// without checking their infos, as `define_definition` does.
    pub fn enter_definition(
        &mut self,
        id: NodeId,
        owner: SymbolId,
        member: bool,
    ) -> Result<SymbolId, Refusal> {
        if let Some(s) = self.u.defined_at(self.file, id) {
            return Ok(s);
        }
        let in_class = self.u.symbol(owner).kind == Kind::Class;
        let (kind, mods, params) = match view(self.ast(), id) {
            View::TypeDef { mods, .. } => (Kind::Type, mods.to_vec(), Vec::new()),
            View::DefDef { parts, .. } => (Kind::Def, parts.mods.to_vec(), parts.params.to_vec()),
            View::ValDef { mods, .. } => (Kind::Val, mods.to_vec(), Vec::new()),
            View::Param { mods, .. } if self.tag(id) == TYPEPARAM => {
                (Kind::TypeParam, mods.to_vec(), Vec::new())
            }
            View::Param { mods, .. } if in_class => (Kind::Val, mods.to_vec(), Vec::new()),
            View::Param { mods, .. } => (Kind::Param, mods.to_vec(), Vec::new()),
            _ => return Err("local definition of another kind read from TASTy"),
        };
        let flags = mods.iter().fold(Flags::default(), |f, &m| f.with(self.tag(m)));
        let flags = match in_class && self.tag(id) == PARAM {
            true => flags.with(PARAMsetter),
            false => flags,
        };
        let s = self.u.define(Symbol {
            name: self.name(id),
            kind,
            owner: Some(owner),
            flags,
            target: None,
            is_extern: false,
            derived: self.is_derived_name(id),
            decls: Vec::new(),
            tree: Some((self.file, id)),
        });
        if !member {
            self.u.unenter(s);
        }
        self.annotate_quoted(s, &mods);

        for p in params {
            if matches!(self.tag(p), PARAM | TYPEPARAM) {
                self.enter_definition(p, s, true)?;
            }
        }
        Ok(s)
    }

    /// Checks and normalizes the infos of the parameters of `sym`, entered by
    /// `enter_definition`, then its own.
    pub fn complete_definition(&mut self, sym: SymbolId) -> Result<(), Refusal> {
        let params = match self.u.symbol(sym).tree.map(|(_, id)| view(self.ast(), id)) {
            Some(View::DefDef { parts, .. }) => parts.params.to_vec(),
            _ => Vec::new(),
        };
        for p in params {
            if let Some(param) = self.u.defined_at(self.file, p) {
                self.complete_definition(param)?;
            }
        }

        let info = self.u.info(sym);
        self.check(info)?;
        let normalized = crate::typer::seen_from::normalized(self.u, info);
        if normalized != info {
            self.u.set_info(sym, normalized);
        }
        Ok(())
    }
}
