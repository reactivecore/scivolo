// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The method definitions macros build with `quotes.reflect`: `DefDef(sym, rhsFn)` with
//! parameters made from the method's type.

use super::Reflect;
use crate::tpd::TNodeId;
use crate::typer::Refusal;
use syntax::ast::Span;
use tasty::tags::{ERASED, GIVEN, IMPLICIT};
use tasty::{Flags, Kind, NameId, Symbol, SymbolId, Type, TypeId};

impl Reflect<'_> {
    /// New parameter definitions of method `s` by clause, from its type (the parameter symbols
    /// of dotty's `polyDefDef`): type parameters as `TypeDef`s, bounds, parameter types and later
    /// clauses referring to the parameters; without spans until a tree around them is positioned.
    pub fn method_params(&mut self, s: SymbolId) -> Result<Vec<Vec<TNodeId>>, Refusal> {
        let mut t = self.u.info(s);
        let mut clauses = Vec::new();
        loop {
            match *self.u.ty(t) {
                Type::Method { binder, params, result, implicit, contextual } => {
                    let (names, infos): (Vec<NameId>, Vec<TypeId>) =
                        self.u.params_of(params).iter().copied().unzip();
                    let syms: Vec<SymbolId> =
                        names.iter().map(|&n| self.new_param(s, n, Kind::Param)).collect();
                    let refs: Vec<TypeId> =
                        syms.iter().map(|&p| self.u.intern_type(Type::Sym(None, p))).collect();
                    let mut clause = Vec::new();
                    for (&p, info) in syms.iter().zip(infos) {
                        let info = self.u.subst(info, binder, &names, &refs);
                        clause.push(self.value_param_def(p, info, (implicit, contextual))?);
                    }
                    clauses.push(clause);
                    t = self.u.subst(result, binder, &names, &refs);
                }
                Type::Poly { binder, params, result } => {
                    let (names, bounds): (Vec<NameId>, Vec<TypeId>) =
                        self.u.params_of(params).iter().copied().unzip();
                    let syms: Vec<SymbolId> =
                        names.iter().map(|&n| self.new_param(s, n, Kind::TypeParam)).collect();
                    let refs: Vec<TypeId> =
                        syms.iter().map(|&p| self.u.intern_type(Type::Sym(None, p))).collect();
                    let mut clause = Vec::new();
                    for (&p, b) in syms.iter().zip(bounds) {
                        let info = self.u.subst(b, binder, &names, &refs);
                        self.u.set_info(p, info);
                        clause.push(self.type_param_def(p));
                    }
                    clauses.push(clause);
                    t = self.u.subst(result, binder, &names, &refs);
                }
                _ => return Ok(clauses),
            }
        }
    }

    /// The definition of value parameter `p` of type `info` in a clause that is `implicit` or
    /// `contextual`.
    fn value_param_def(
        &mut self,
        p: SymbolId,
        info: TypeId,
        (implicit, contextual): (bool, bool),
    ) -> Result<TNodeId, Refusal> {
        self.u.set_info(p, info);
        let mut flags = self.u.symbol(p).flags;
        if self.u.is_erased_param(info) {
            flags = flags.with(ERASED);
        }
        match (contextual, implicit) {
            (true, _) => flags = flags.with(GIVEN),
            (_, true) => flags = flags.with(IMPLICIT),
            _ => {}
        }
        self.u.set_flags(p, flags);
        let tpt = self.type_tree(info);
        Ok(self.build()?.val_def(p, tpt, None, Span::NONE))
    }

    fn new_param(&mut self, owner: SymbolId, name: NameId, kind: Kind) -> SymbolId {
        let p = self.u.define(Symbol {
            name: self.u.name(name).to_owned(),
            kind,
            owner: None,
            flags: Flags::default(),
            target: None,
            is_extern: false,
            name_kind: self.names.name_kind(self.u.name(name)),
            decls: Vec::new(),
            tree: None,
        });
        self.u.set_owner(p, owner);
        p
    }

    /// `DefDef(s, rhsFn)` of method `s` with parameter definitions `params` and the right-hand
    /// side `rhsFn` made, positioned as by `with_default_pos`.
    pub fn def_def(
        &mut self,
        s: SymbolId,
        params: &[Vec<TNodeId>],
        rhs: Option<TNodeId>,
    ) -> Result<TNodeId, Refusal> {
        let def = self.unpositioned_def_def(s, params, rhs)?;
        Ok(self.with_default_pos(def))
    }

    /// `def_def` without a span (dotty's `tpd.DefDef(sym, rhsFn)`).
    pub fn unpositioned_def_def(
        &mut self,
        s: SymbolId,
        params: &[Vec<TNodeId>],
        rhs: Option<TNodeId>,
    ) -> Result<TNodeId, Refusal> {
        if self.u.symbol(s).kind != Kind::Def {
            return Err(Refusal::gap("DefDef.apply of a symbol other than a method"));
        }
        let mut result = self.u.info(s);
        for clause in params {
            match *self.u.ty(result) {
                Type::Method { binder, params: ps, result: r, .. }
                | Type::Poly { binder, params: ps, result: r } => {
                    let names: Vec<NameId> = self.u.params_of(ps).iter().map(|&(n, _)| n).collect();
                    let refs: Vec<TypeId> = (clause.iter())
                        .map(|&p| self.tpd.sym(p).map(|p| self.u.intern_type(Type::Sym(None, p))))
                        .collect::<Option<_>>()
                        .ok_or(Refusal::gap("a parameter without a symbol"))?;
                    result = self.u.subst(r, binder, &names, &refs);
                }
                _ => break,
            }
        }
        let tpt = self.type_tree(result);
        let clauses: Vec<&[TNodeId]> = params.iter().map(Vec::as_slice).collect();
        Ok(self.build()?.def_def(s, &clauses, tpt, rhs, Span::NONE))
    }
}
