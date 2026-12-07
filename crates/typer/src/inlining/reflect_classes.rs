// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//! The classes macros make with `quotes.reflect`: `Symbol.newClass`, `ClassDef.apply`, and the
//! `New` and `TypeIdent` trees that instantiate them.

use super::Reflect;
use crate::defn::type_ref;
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::Refusal;
use names::nme;
use syntax::ast::{Span, TName};
use tasty::tags::{ABSTRACT, FINAL, LOCAL, OBJECT, PARAMsetter, PRIVATE, SYNTHETIC, TRAIT};
use tasty::{Flags, Kind, Symbol, SymbolId, TypeId};

impl Reflect<'_> {
    /// `Symbol.newClass(owner, name, ..)` with class flags `flags`: a class with a constructor,
    /// its parents set by `class_parents`, the constructor's type by `class_constructor` and
    /// its declarations entered by `enter_decls`.
    pub fn new_class(&mut self, owner: SymbolId, name: &str, flags: u64) -> Result<SymbolId, Refusal> {
        if flags & ![ABSTRACT, TRAIT, FINAL].iter().fold(0, |b, &t| b | 1u64 << t) != 0 {
            return Err(Refusal::gap("Symbol.newClass with flags other than Abstract, Trait or Final"));
        }
        Ok(self.class_of(owner, name, Flags(flags)))
    }

    /// `Symbol.newModule(owner, name, ..)`: an object and its module class, made as by
    /// `new_class`.
    pub fn new_module(&mut self, owner: SymbolId, name: &str) -> (SymbolId, SymbolId) {
        let class = self.class_of(owner, &format!("{name}$"), Flags::default().with(OBJECT));
        let module = self.define(name, Kind::Val, owner, Flags::default().with(OBJECT));
        let tpe = type_ref(self.u, class);
        self.u.set_info(module, tpe);
        (module, class)
    }

    fn class_of(&mut self, owner: SymbolId, name: &str, flags: Flags) -> SymbolId {
        let class = self.define(name, Kind::Class, owner, flags);
        let ctor = self.define(nme::CONSTRUCTOR, Kind::Def, class, Flags::default().with(SYNTHETIC));
        self.u.enter(ctor);
        let dummy = self.define(&format!("<local {name}>"), Kind::Val, class, Flags::default());
        self.u.enter(dummy);
        class
    }

    pub fn class_parents(&mut self, class: SymbolId, parents: Vec<TypeId>) -> Result<(), Refusal> {
        if parents.iter().any(|&p| self.u.class_symbol(p).is_none()) {
            return Err(Refusal::gap("Symbol.newClass with a parent other than a class type"));
        }
        self.u.set_parents(class, parents);
        Ok(())
    }

    pub fn constructor(&mut self, class: SymbolId) -> Result<SymbolId, Refusal> {
        let ctor = self.u.decl(class, nme::CONSTRUCTOR).ok().and_then(|c| c.first().copied());
        ctor.ok_or(Refusal::gap("a class without a constructor"))
    }

    /// Enters `decls`, symbols owned by `class`, into its declarations.
    pub fn enter_decls(&mut self, class: SymbolId, decls: &[SymbolId]) -> Result<(), Refusal> {
        for &d in decls {
            if self.u.symbol(d).owner != Some(class) {
                return Err(Refusal::gap("Symbol.newClass with a declaration of another owner"));
            }
            if !self.u.symbol(class).decls.contains(&d) {
                self.u.enter(d);
            }
        }
        Ok(())
    }

    /// `ClassDef(cls, parents, body)` of a class `Symbol.newClass` made with constructor
    /// parameter definitions `params` by clause: the type parameters and fields of the
    /// parameters first in its body, its parents as given.
    pub fn class_def(
        &mut self,
        cls: SymbolId,
        (params, parents): (&[Vec<TNodeId>], &[TNodeId]),
        body: &[TNodeId],
    ) -> Result<TNodeId, Refusal> {
        let span = self.span;
        let ctor = self.constructor(cls)?;
        let dummy = format!("<local {}>", self.u.symbol(cls).name);
        let dummy = crate::special::entered(self.u, cls, &dummy, Kind::Val);
        let unit = self.u.class_ref(crate::defn::UNIT);
        let tpt = self.type_tree(unit);
        let clauses: Vec<&[TNodeId]> = params.iter().map(Vec::as_slice).collect();
        let constr = self.build()?.def_def(ctor, &clauses, tpt, None, Span::NONE);
        let constr = self.positioned(constr);
        let mut stats: Vec<TNodeId> = Vec::new();
        for p in self.u.type_params(cls) {
            let def = self.type_param_def(p);
            stats.push(self.with_default_pos(def));
        }
        let mut fields: Vec<SymbolId> = self.u.symbol(cls).decls.clone();
        fields.retain(|&f| self.u.symbol(f).flags.has(PARAMsetter));
        for f in fields {
            let info = self.u.info(f);
            let tpt = self.type_tree(info);
            stats.push(self.build()?.val_def(f, tpt, None, span));
        }
        stats.extend_from_slice(body);
        let (parents, body) = (self.tpd.list(parents), self.tpd.list(&stats));
        let self_ = self.self_def(cls)?;
        let template = T::Template { constr, parents, self_, body };
        let template = self.tpd.node(template, Span::NONE, None, dummy);
        let template = self.positioned(template);
        let name = TName { name: self.names.intern(&self.u.symbol(cls).name), is_type: true };
        let class_def = self.tpd.node(T::TypeDef { name, rhs: template }, Span::NONE, None, Some(cls));
        Ok(self.positioned(class_def))
    }

    /// The self definition `_: S & C` of class `C` with given self type `S`, none without one
    /// (dotty's `tpd.ClassDef` with `newSelfSym`).
    fn self_def(&mut self, cls: SymbolId) -> Result<Option<TNodeId>, Refusal> {
        if self.u.given_self_type(cls).is_none() {
            return Ok(None);
        }
        let info = self.u.self_type(cls);
        let flags = Flags::default().with(PRIVATE).with(LOCAL);
        let sym = self.define(nme::WILDCARD, Kind::Val, cls, flags);
        self.u.set_info(sym, info);
        let tpt = self.type_tree(info);
        Ok(Some(self.build()?.val_def(sym, tpt, None, Span::NONE)))
    }

    /// `TypeIdent(sym)`: a type tree of the type of `sym` (dotty's `tpd.ref` of a type).
    pub fn type_ident(&mut self, s: SymbolId) -> Result<TNodeId, Refusal> {
        if !self.u.is_type_symbol(s) {
            return Err(Refusal::gap("TypeIdent of a term"));
        }
        let tpe = type_ref(self.u, s);
        Ok(self.tpd.node(T::TypeTree { inferred: false }, self.span, Some(tpe), None))
    }

    /// `New(tpt)`.
    pub fn new_(&mut self, tpt: TNodeId) -> TNodeId {
        let tpe = self.tpd.tpe(tpt);
        self.tpd.node(T::New { tpt }, self.span, Some(tpe), None)
    }

    /// The definition of type parameter `p`, of its bounds, without a span (dotty's
    /// `tpd.TypeDef(sym)`).
    pub fn type_param_def(&mut self, p: SymbolId) -> TNodeId {
        let name = TName { name: self.names.intern(&self.u.symbol(p).name), is_type: true };
        let info = self.u.info(p);
        let rhs = self.type_tree(info);
        let tpe = type_ref(self.u, p);
        self.tpd.node(T::TypeDef { name, rhs }, Span::NONE, Some(tpe), Some(p))
    }

    pub fn define(&mut self, name: &str, kind: Kind, owner: SymbolId, flags: Flags) -> SymbolId {
        let s = self.u.define(Symbol {
            name: name.to_owned(),
            kind,
            owner: None,
            flags,
            target: None,
            is_extern: false,
            name_kind: self.names.name_kind(name),
            decls: Vec::new(),
            tree: None,
        });
        self.u.set_owner(s, owner);
        s
    }
}
