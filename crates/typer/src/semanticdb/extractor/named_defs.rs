// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/ExtractSemanticDB.scala
//   compiler/src/dotty/tools/dotc/ast/Trees.scala

use super::excluded::{
    excluded_def, excluded_symbol, is_anonymous_class, is_implicit_class_conversion, is_synthetic_with_ident,
};
use super::in_source::source_name;
use super::{Extractor, has_length};
use crate::semanticdb::infos::SymbolKinds;
use crate::semanticdb::is_global;
use crate::tpd::{List, TNodeId, Tree};
use crate::typer::bean_properties::is_bean_accessor;
use syntax::ast::{Span, TName};
use tasty::tags::{ENUM, GIVEN, MUTABLE, PRIVATE};
use tasty::{Kind, SymbolId};

impl Extractor<'_> {
    /// Finds the definitions in definition `t` of a value, method, type or pattern variable, then
    /// records `t` itself, or only names its symbol if it gets no occurrence; nothing for an
    /// object's value or a bean accessor (dotty's `traverse` of a `NamedDefTree`).
    pub fn named_def(&mut self, t: TNodeId) {
        let Some(sym) = self.tpd.sym(t) else { return };
        if self.u.symbol(sym).kind == Kind::Val && self.u.is_module(sym) || is_bean_accessor(self.u, sym) {
            return;
        }
        self.named_def_children(t, sym);
        let kinds = self.symbol_kinds(t, sym);
        if !excluded_def(self.u, sym) && (has_length(self.tpd.span(t)) || is_anonymous_class(self.u, sym)) {
            let at = self.name_span(t, sym);
            self.register_definition(sym, at, None, kinds);
            if let Some(within) = self.u.access_qualifier(sym) {
                let at = self.span_of_name(within, self.tpd.span(t));
                self.use_guarded(None, within, at);
            }
        } else if !excluded_symbol(self.u, sym) {
            self.name_symbol(t, sym, kinds);
        }
    }

    /// Finds the definitions inside definition `t` of `sym`: none in an enum case's value, in a
    /// self type or in the patterns of a pattern definition; of a secondary constructor those in
    /// its term parameters and body; of a synthetic method only the names of its parameters.
    fn named_def_children(&mut self, t: TNodeId, sym: SymbolId) {
        let tpd = self.tpd;
        let flags = self.u.symbol(sym).flags;
        match *tpd.tree(t) {
            Tree::ValDef { rhs, .. } if flags.has(ENUM) => {
                for p in rhs.map_or(Vec::new(), |r| self.enum_case_parents(r)) {
                    self.traverse(p);
                }
            }
            Tree::ValDef { tpt, .. } if self.selves.contains(&t) => {
                if has_length(tpd.span(tpt)) {
                    self.traverse(tpt);
                }
            }
            Tree::DefDef { paramss, rhs, .. } if self.u.is_constructor(sym) => {
                let clauses = tpd.clause_items(paramss);
                let trailing = if clauses.first().is_some_and(|&c| self.is_type_clause(c)) { 1 } else { 0 };
                clauses[trailing..].iter().for_each(|&c| self.traverse_list(c));
                rhs.into_iter().for_each(|r| self.traverse(r));
            }
            Tree::DefDef { paramss, rhs, .. } if is_synthetic_with_ident(self.u, sym) => {
                for &p in tpd.clause_items(paramss).iter().flat_map(|&c| tpd.items(c)) {
                    if let Some(param) = tpd.sym(p) {
                        self.name_symbol(p, param, SymbolKinds::default());
                    }
                }
                self.local_body(sym, rhs);
            }
            Tree::ValDef { tpt, rhs, .. } if is_synthetic_with_ident(self.u, sym) => {
                if flags.has(GIVEN) {
                    self.traverse(tpt);
                }
                self.local_body(sym, rhs);
            }
            Tree::ValDef { rhs: Some(rhs), .. } if let Some((selected, pat)) = self.pattern_def(rhs) => {
                self.traverse(selected);
                self.pattern_references(pat).into_iter().for_each(|p| self.traverse(p));
            }
            Tree::TypeDef { rhs, .. } if self.is_class_type_param(sym) && self.is_type_lambda(rhs) => {}
            _ if is_implicit_class_conversion(self.u, sym) => {}
            _ => self.traverse_children(t),
        }
    }

    /// Finds the definitions in the term parameters of primary constructor `constr`, recording
    /// them as `val`s or `var`s if class body `body` has a public field of their name, then in the
    /// bounds of its type parameters (dotty's `ctorParams`).
    pub fn constructor_params(&mut self, constr: TNodeId, body: List) {
        let tpd = self.tpd;
        let Tree::DefDef { paramss, .. } = *tpd.tree(constr) else { return };
        let clauses = tpd.clause_items(paramss);
        for &p in clauses.iter().flat_map(|&c| tpd.items(c)) {
            let Tree::ValDef { name, tpt, .. } = *tpd.tree(p) else { continue };
            self.traverse(tpt);
            if let Some(param) = tpd.sym(p).filter(|&s| !excluded_symbol(self.u, s)) {
                let kinds = self.getter_kinds(name, body);
                self.name_symbol(p, param, kinds);
            }
            self.traverse(tpt);
        }
        for &p in clauses.first().filter(|&&c| self.is_type_clause(c)).map_or(&[][..], |&c| tpd.items(c)) {
            if let Tree::TypeDef { rhs, .. } = *tpd.tree(p) {
                self.traverse(rhs);
            }
        }
    }

    /// Names `sym` defined by `t`, numbering it if local, and records its information with
    /// `kinds` (dotty's `registerSymbol`).
    pub fn name_symbol(&mut self, t: TNodeId, sym: SymbolId, kinds: SymbolKinds) {
        let at = self.name_span(t, sym);
        self.register_symbol(sym, kinds, at.exists().then(|| at.start()));
    }

    /// Determines the kinds of the constructor parameter named `name` by the field of its name in
    /// class body `body`: `var` or `val` if public, none if private or missing (dotty's
    /// `findGetters`).
    fn getter_kinds(&self, name: TName, body: List) -> SymbolKinds {
        let tpd = self.tpd;
        let getter = tpd.items(body).iter().find_map(|&s| match *tpd.tree(s) {
            Tree::ValDef { name: n, .. } if n == name => {
                tpd.sym(s).filter(|&g| !self.u.symbol(g).flags.has(PRIVATE))
            }
            _ => None,
        });
        match getter.map(|g| self.u.symbol(g).flags.has(MUTABLE)) {
            Some(true) => SymbolKinds(SymbolKinds::VAR),
            Some(false) => SymbolKinds(SymbolKinds::VAL),
            None => SymbolKinds::default(),
        }
    }

    /// Determines whether the statements of a block, `stats`, are all synthetic definitions, as
    /// lifting arguments makes (dotty's `isProbablyLifted`).
    pub fn is_probably_lifted(&self, stats: List) -> bool {
        self.tpd.items(stats).iter().all(|&s| {
            matches!(self.tpd.tree(s), Tree::ValDef { .. } | Tree::DefDef { .. })
                && self.tpd.sym(s).is_some_and(|sym| is_synthetic_with_ident(self.u, sym))
        })
    }

    /// Keeps right-hand side `rhs` of synthetic definition `sym` if it is local (dotty's
    /// `localBodies`).
    fn local_body(&mut self, sym: SymbolId, rhs: Option<TNodeId>) {
        if let Some(rhs) = rhs.filter(|_| !is_global(self.u, sym)) {
            self.local_bodies.insert(sym, rhs);
        }
    }

    /// Determines the span of the first occurrence of `sym`'s name in the source from the start of
    /// `span`, else of the name at that start (dotty's `spanOfSymbol`).
    fn span_of_name(&self, sym: SymbolId, span: Span) -> Span {
        let name = source_name(self.u, sym);
        let from = (span.start() - self.base) as usize;
        let found = self.source.text.get(from..).and_then(|rest| rest.find(name));
        let start = span.start() + found.unwrap_or(0) as u32;
        Span::new(start, start + name.len() as u32, start)
    }

    /// Determines whether parameter clause `clause` holds type parameters.
    fn is_type_clause(&self, clause: List) -> bool {
        self.tpd.items(clause).first().is_some_and(|&p| matches!(self.tpd.tree(p), Tree::TypeDef { .. }))
    }

    /// The parents written in the source of the anonymous class that right-hand side `rhs` of
    /// an enum case's value defines first, if it does.
    fn enum_case_parents(&self, rhs: TNodeId) -> Vec<TNodeId> {
        let tpd = self.tpd;
        let Tree::Block { stats, .. } = *tpd.tree(rhs) else { return Vec::new() };
        let Some(&Tree::TypeDef { rhs: template, .. }) = tpd.items(stats).first().map(|&s| tpd.tree(s))
        else {
            return Vec::new();
        };
        let Tree::Template { parents, .. } = *tpd.tree(template) else { return Vec::new() };
        let zero_extent = |s: Span| s.exists() && s.start() == s.end();
        tpd.items(parents).iter().copied().filter(|&p| !zero_extent(tpd.span(p))).collect()
    }

    /// Determines whether `sym` is a type parameter of a class.
    fn is_class_type_param(&self, sym: SymbolId) -> bool {
        let s = self.u.symbol(sym);
        s.kind == Kind::TypeParam && s.owner.is_some_and(|o| self.u.symbol(o).kind == Kind::Class)
    }

    /// Determines whether the bounds `rhs` of a type parameter have a type lambda as upper bound.
    fn is_type_lambda(&self, rhs: TNodeId) -> bool {
        match *self.tpd.tree(rhs) {
            Tree::LambdaTypeTree { .. } => true,
            Tree::TypeBoundsTree { hi, .. } => matches!(self.tpd.tree(hi), Tree::LambdaTypeTree { .. }),
            _ => false,
        }
    }
}
