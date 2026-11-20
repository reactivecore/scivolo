// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala
//! Matches, `try` and `throw`, and the patterns of their cases (dotty's `MATCH`, `TRY`, `THROW`,
//! `CASEDEF`, `BIND`, `ALTERNATIVE`, `UNAPPLY`), typed as `TypeAssigner` types them.

use super::{Refusal, Unpickler};
use crate::tpd::{MatchKind, TNodeId, Tree as T};
use names::nme;
use syntax::ast::TName;
use tasty::tags::*;
use tasty::{Flags, Kind, NodeId, Symbol, SymbolId, Type, TypeId, View, view};

impl Unpickler<'_> {
    /// `MATCH` of a selector, or a `summonFrom` without one; typed as its cases' lub.
    pub fn match_(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let View::Match { prefix, sel, cases } = view(self.ast(), id) else {
            return Err("match of another kind read from TASTy");
        };
        let kind = match (prefix, sel) {
            (Some(INLINE) | Some(IMPLICIT), _) | (_, None) => MatchKind::Inline,
            (Some(SUBMATCH), _) => MatchKind::Sub,
            (None, _) => MatchKind::Plain,
            (Some(_), _) => return Err("match of another kind read from TASTy"),
        };
        let cases = cases.to_vec();
        let selector = sel.map(|s| self.term(s)).transpose()?;
        let cases = cases.into_iter().map(|c| self.case_def(c)).collect::<Result<Vec<_>, _>>()?;
        let tpe = self.lub_of(&cases);
        let cases = self.tpd.list(&cases);
        Ok(self.bare(T::Match { selector, cases, kind }, Some(tpe), None))
    }

    /// `TRY`: typed as the lub of its expression and cases.
    pub fn try_(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let k = self.kids(id);
        let expr = self.term(k[0])?;
        let mut cases = Vec::new();
        let mut finalizer = None;
        for &c in &k[1..] {
            match self.tag(c) {
                CASEDEF => cases.push(self.case_def(c)?),
                _ => finalizer = Some(self.term(c)?),
            }
        }
        let tpe = self.lub_of(&[&[expr][..], &cases].concat());
        let cases = self.tpd.list(&cases);
        Ok(self.bare(T::Try { expr, cases, finalizer }, Some(tpe), None))
    }

    /// `THROW`: a call of dotty's `<special-ops>.throw`, its function at the start of its
    /// argument.
    pub fn throw(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let expr = self.term(self.kids(id)[0])?;
        let throw = crate::special::throw_method(self.u);
        let fun_tpe = self.u.intern_type(Type::Sym(None, throw));
        let name = TName { name: self.names.intern(nme::THROW), is_type: false };
        let fun = self.bare(T::Ident { name }, Some(fun_tpe), Some(throw));
        let nothing = self.class_type("scala.Nothing")?;
        let args = self.tpd.list(&[expr]);
        let t = self.bare(T::Apply { fun, args }, Some(nothing), None);
        let t = self.positioned(id, t);
        let at = match self.tpd.span(expr) {
            s if s.exists() => s.start_pos(),
            _ => self.tpd.span(t).to_synthetic(),
        };
        self.tpd.get_mut(fun).span = at;
        Ok(t)
    }

    fn case_def(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let View::CaseDef { pat, rhs, guard } = view(self.ast(), id) else {
            return Err("case of another kind read from TASTy");
        };
        self.define_type_binds(pat);
        let pat = self.term(pat)?;
        let guard = guard.map(|g| self.term(g)).transpose()?;
        let body = self.term(rhs)?;
        let t = self.bare(T::CaseDef { pat, guard, body }, None, None);
        Ok(self.positioned(id, t))
    }

    /// `BIND` of a term: its symbol defined with the type the tree states.
    pub fn bind(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let k = self.kids(id);
        if matches!(self.tag(self.ast().deref(k[0])), TYPEBOUNDS) {
            return Err("type binding read from TASTy");
        }
        let sym = match self.u.defined_at(self.file, id) {
            Some(s) => s,
            None => self.define_bind(id, k[0]),
        };
        let info = self.u.info(sym);
        self.check(info)?;
        self.note_pattern_given(sym, info);
        let body = self.term(k[1])?;
        let name = self.tname(id, false);
        let tpe = self.u.intern_type(Type::Sym(None, sym));
        Ok(self.bare(T::Bind { name, body }, Some(tpe), Some(sym)))
    }

    /// Defines the type variables the patterns under `pat` but not under a nested definition bind,
    /// owned by the current owner (dotty's `OwnerTree.findOwner`); for a definition's body also
    /// those an inferred type outside their case refers to, as TASTy before 3.4 may.
    pub fn define_type_binds(&mut self, pat: NodeId) {
        self.define_type_bind(pat);
        for c in self.kids(pat) {
            if !matches!(self.tag(c), VALDEF | DEFDEF | TYPEDEF | TEMPLATE) {
                self.define_type_binds(c);
            }
        }
    }

    /// Defines the type variable at `pat` if it is a type `BIND` not yet defined.
    fn define_type_bind(&mut self, pat: NodeId) {
        let k = self.kids(pat);
        let is_type =
            |p: &Self| p.tag(pat) == BIND && matches!(p.tag(p.ast().deref(k[0])), TYPEBOUNDS | TYPEBOUNDStpt);
        if is_type(self) && self.u.defined_at(self.file, pat).is_none() {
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

    fn define_bind(&mut self, id: NodeId, tpe: NodeId) -> SymbolId {
        let modifiers = self.kids(id).into_iter().map(|m| self.tag(m)).collect::<Vec<_>>();
        let flags = [GIVEN, IMPLICIT]
            .into_iter()
            .filter(|f| modifiers.contains(f))
            .fold(Flags::default().with(CASE), Flags::with);
        let s = self.u.define(Symbol {
            name: self.name(id),
            kind: Kind::Val,
            owner: Some(self.owner),
            flags,
            target: None,
            is_extern: false,
            derived: self.is_derived_name(id),
            decls: Vec::new(),
            tree: Some((self.file, id)),
        });
        self.u.unenter(s);
        let info = self.ty(tpe);
        self.u.set_info(s, info);
        s
    }

    /// `ALTERNATIVE`: typed as the lub of its alternatives.
    pub fn alternative(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let trees = self.kids(id).into_iter().map(|t| self.term(t)).collect::<Result<Vec<_>, _>>()?;
        let tpe = self.lub_of(&trees);
        let trees = self.tpd.list(&trees);
        Ok(self.bare(T::Alternative { trees }, Some(tpe), None))
    }

    /// `UNAPPLY`: the extractor, its implicit arguments and patterns, of the type the tree states;
    /// a quote pattern as TASTy before 3.5 encodes it read as that quote pattern.
    pub fn unapply(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let k = self.kids(id);
        let fun = self.term(k[0])?;
        let encoded = self.alias_pattern_types(id, fun)?;
        let n = k[1..].iter().take_while(|&&a| self.tag(a) == IMPLICITarg).count();
        let implicits =
            k[1..1 + n].iter().map(|&a| self.term(self.kids(a)[0])).collect::<Result<Vec<_>, _>>()?;
        let tpe = self.ty(k[1 + n]);
        let patterns = k[2 + n..].iter().map(|&p| self.term(p)).collect::<Result<Vec<_>, _>>()?;
        if encoded {
            let pattern = self.decoded_pattern(fun, &implicits, &patterns)?;
            return Ok(self.bare(pattern, Some(tpe), None));
        }
        let (implicits, patterns) = (self.tpd.list(&implicits), self.tpd.list(&patterns));
        Ok(self.bare(T::UnApply { fun, implicits, patterns }, Some(tpe), None))
    }

    /// The lub of the types of `trees`, of a case its body's.
    fn lub_of(&mut self, trees: &[TNodeId]) -> TypeId {
        crate::tpd::lub_of(self.tpd, self.u, trees)
    }
}
