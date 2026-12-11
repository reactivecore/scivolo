// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//! Classes and type aliases: the symbols of local ones with the members of the template (dotty's
//! `createMemberSymbol`, `indexStats`), and the definitions of all (`readTemplate`).

use super::{Refusal, Unpickler};
use crate::tpd::{TNodeId, Tree as T};
use tasty::tags::*;
use tasty::{Flags, Kind, NodeId, Symbol, SymbolId, Type, TypeId, View, view};

/// The parts of a template read so far.
struct TemplateParts {
    class: SymbolId,
    constr: Option<TNodeId>,
    parents: Vec<TNodeId>,
    body: Vec<TNodeId>,
    self_: Option<TNodeId>,
}

impl Unpickler<'_> {
    /// Defines the class at `id`, owned by `owner` and among its declarations if `member`, with
    /// the members of its template, all entered before the infos of those not classes are checked
    /// (dotty's `indexStats`), and its local dummy; the one defined before if read already.
    pub fn define_class(&mut self, id: NodeId, owner: SymbolId, member: bool) -> Result<SymbolId, Refusal> {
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
        let mut entered = Vec::new();
        for k in self.kids(rhs) {
            match (self.tag(k), view(self.ast(), k)) {
                (TYPEDEF, View::TypeDef { is_class: true, .. }) => _ = self.define_class(k, class, true)?,
                (TYPEPARAM | PARAM | VALDEF | DEFDEF | TYPEDEF, _)
                    if self.u.defined_at(self.file, k).is_none() =>
                {
                    entered.push(self.enter_definition(k, class, true)?);
                }
                _ => {}
            }
        }
        for s in entered {
            self.complete_definition(s)?;
        }
        self.local_dummy(class);
        Ok(class)
    }

    /// The local dummy of class `class`, which owns the statements of its template.
    fn local_dummy(&mut self, class: SymbolId) -> SymbolId {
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

    /// The definition of the class or type alias at `id`.
    pub fn type_def(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let sym = self.u.defined_at(self.file, id).ok_or("a type definition without a symbol")?;
        let View::TypeDef { rhs, is_class, .. } = view(self.ast(), id) else {
            return Err("type definition of another kind read from TASTy");
        };
        let name = self.tname(id, true);
        if !is_class {
            let tpt = match self.tpt(rhs) {
                Err(what) if self.stubs.is_some() => {
                    let info = self.u.info(sym);
                    if !self.info_stands_for_rhs(sym, info) {
                        return Err(what);
                    }
                    self.check(info)?;
                    self.bare(T::TypeTree { inferred: false }, Some(info), None)
                }
                tpt => tpt?,
            };
            let t = self.bare(T::TypeDef { name, rhs: tpt }, None, Some(sym));
            return Ok(self.positioned(id, t));
        }
        let dummy = self.local_dummy(sym);
        let outer = std::mem::replace(&mut self.owner, dummy);
        let template = self.template(rhs, dummy);
        self.owner = outer;
        let t = self.bare(T::TypeDef { name, rhs: template? }, None, Some(sym));
        Ok(self.positioned(id, t))
    }

    /// Whether type tree of info `info` may stand for the right-hand side of alias `sym`, which
    /// no lowered code reads: a member of a class or package, neither opaque nor a match type.
    fn info_stands_for_rhs(&mut self, sym: SymbolId, info: tasty::TypeId) -> bool {
        let s = self.u.symbol(sym);
        let member = s.owner.is_some_and(|o| matches!(self.u.symbol(o).kind, Kind::Class | Kind::Package));
        let mut body = info;
        while let Type::Alias(t) | Type::Lambda { result: t, .. } = *self.u.ty(body) {
            body = t;
        }
        member && !s.is_opaque() && !matches!(self.u.ty(body), Type::Match { .. })
    }

    /// The template at `id` of a class whose local dummy is `dummy` (dotty's `readTemplate`).
    fn template(&mut self, id: NodeId, dummy: SymbolId) -> Result<TNodeId, Refusal> {
        let class = self.u.symbol(dummy).owner.ok_or("a local dummy without a class")?;
        let mut parts =
            TemplateParts { class, constr: None, parents: Vec::new(), body: Vec::new(), self_: None };
        for k in self.kids(id) {
            self.template_part(k, &mut parts)?;
        }
        let TemplateParts { constr, parents, body, self_, .. } = parts;
        let constr = constr.ok_or("a class without a constructor")?;
        let (parents, body) = (self.tpd.list(&parents), self.tpd.list(&body));
        let t = self.bare(T::Template { constr, parents, self_, body }, None, Some(dummy));
        Ok(self.positioned(id, t))
    }

    /// Adds the part of a template at `id` to `parts`: a parameter, parent, self definition,
    /// constructor or statement.
    fn template_part(&mut self, k: NodeId, parts: &mut TemplateParts) -> Result<(), Refusal> {
        let before_constr = parts.constr.is_none();
        match self.tag(k) {
            PARAM if self.stubs.is_some() => {
                let accessor = self.param(k)?;
                self.param_accessor(accessor);
                parts.body.push(accessor);
            }
            TYPEPARAM | PARAM => parts.body.push(self.param(k)?),
            SELFDEF => parts.self_ = Some(self.self_def(k, parts.class)?),
            DEFDEF if before_constr => parts.constr = Some(self.member(k)?),
            VALDEF | DEFDEF => parts.body.extend(self.member_kept(k)?),
            TYPEDEF => parts.body.push(self.type_def(k)?),
            IMPORT | EXPORT => parts.body.extend(self.import_kept(k)?),
            tag if is_modifier(tag) => {}
            APPLY | TYPEAPPLY | BLOCK | NEW if before_constr => parts.parents.push(self.term(k)?),
            _ if before_constr => parts.parents.push(self.tpt(k)?),
            _ => parts.body.push(self.term(k)?),
        }
        Ok(())
    }

    /// Makes the symbol of class parameter `def`, entered as a parameter, the value it defines
    /// in its class, as a local class's (`define_definition`).
    fn param_accessor(&mut self, def: TNodeId) {
        let Some(s) = self.tpd.sym(def).filter(|&s| self.u.symbol(s).kind == Kind::Param) else { return };
        self.u.set_kind(s, Kind::Val);
        let flags = self.u.symbol(s).flags.with(PARAMsetter);
        self.u.set_flags(s, flags);
    }

    /// The self definition at `id` of class `class`; one of another type than the class's own
    /// is read only in a whole file.
    fn self_def(&mut self, id: NodeId, class: SymbolId) -> Result<TNodeId, Refusal> {
        let name = self.tname(id, false);
        let tpt = self.tpt(self.kids(id).first().copied().ok_or("self definition without a type")?)?;
        let own = self.u.sym_of(self.tpd.tpe(tpt)) == Some(class);
        if !self.u.is_module_class(class) && !own && self.stubs.is_none() {
            return Err("a self type of a local class read from TASTy");
        }
        Ok(self.bare(T::ValDef { name, tpt, rhs: None }, None, None))
    }

    /// The parents of local class `c` as one type, if they do not refer to `locals` (dotty's
    /// `avoid` of a local class reference).
    pub fn class_parents_avoiding(&mut self, tpe: TypeId, locals: &[SymbolId]) -> Option<TypeId> {
        let Some((None, c)) = self.u.sym_ref(tpe) else { return None };
        if !locals.contains(&c) || self.u.symbol(c).kind != Kind::Class {
            return None;
        }
        let parents = self.u.parents(c);
        let (&first, rest) = parents.split_first()?;
        let joined = rest.iter().fold(first, |a, &b| self.u.intern_type(Type::And(a, b)));
        let found =
            self.u.any_part(joined, &mut |u, part| u.sym_of(part).is_some_and(|x| locals.contains(&x)));
        (!found).then_some(joined)
    }
}
