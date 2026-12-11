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

    /// Defines the class at `id`, owned by `owner` and among its declarations if `member`, with
    /// the members of its template, all entered before the infos of those not classes are checked
    /// (dotty's `indexStats`), and its local dummy; the one defined before if read already.
    pub fn define_class(&mut self, id: NodeId, owner: SymbolId, member: bool) -> Result<SymbolId, Refusal> {
        let mut entered = Vec::new();
        let class = self.enter_class(id, owner, member, &mut entered)?;
        for s in entered {
            self.complete_definition(s)?;
        }
        Ok(class)
    }

    /// Enters the class at `id`, owned by `owner` and among its declarations if `member`, its
    /// local dummy and the members of its template, those of nested classes too, without checking
    /// their infos: the members not classes are added to `entered`, to be completed once all
    /// symbols they may refer to exist (dotty's `indexStats`); the one defined before if read
    /// already.
    pub fn enter_class(
        &mut self,
        id: NodeId,
        owner: SymbolId,
        member: bool,
        entered: &mut Vec<SymbolId>,
    ) -> Result<SymbolId, Refusal> {
        if let Some(s) = self.u.defined_at(self.file, id) {
            return Ok(s);
        }
        let View::TypeDef { rhs, mods, .. } = view(self.ast(), id) else {
            return Err("class of another kind read from TASTy");
        };
        let flags = mods.iter().fold(Flags::default(), |f, &m| f.with(self.tag(m)));
        let mods = mods.to_vec();
        let class = self.u.define(Symbol {
            name: self.name(id),
            kind: Kind::Class,
            owner: Some(owner),
            flags,
            target: None,
            is_extern: false,
            name_kind: self.name_kind(id),
            decls: Vec::new(),
            tree: Some((self.file, id)),
        });
        if !member {
            self.u.unenter(class);
        }
        self.annotate_quoted(class, &mods);
        for k in self.kids(rhs) {
            match (self.tag(k), view(self.ast(), k)) {
                (TYPEDEF, View::TypeDef { is_class: true, .. }) => {
                    _ = self.enter_class(k, class, true, entered)?
                }
                (TYPEPARAM | PARAM | VALDEF | DEFDEF | TYPEDEF, _)
                    if self.u.defined_at(self.file, k).is_none() =>
                {
                    entered.push(self.enter_definition(k, class, true)?);
                }
                _ => {}
            }
        }
        self.local_dummy(class);
        Ok(class)
    }

    /// The local dummy of class `class`, which owns the statements of its template.
    pub fn local_dummy(&mut self, class: SymbolId) -> SymbolId {
        let name = format!("<local {}>", self.u.symbol(class).name);
        crate::special::entered(self.u, class, &name, Kind::Val).unwrap_or_else(|| {
            self.u.define(Symbol {
                name,
                kind: Kind::Val,
                owner: Some(class),
                flags: Flags::default(),
                target: None,
                is_extern: false,
                name_kind: tasty::NameKind::Simple,
                decls: Vec::new(),
                tree: None,
            })
        })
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
            name_kind: self.name_kind(id),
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
