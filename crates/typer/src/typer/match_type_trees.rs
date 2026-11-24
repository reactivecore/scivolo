// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Match type trees (dotty's `typedMatchTypeTree` and `typedTypeCase`): a case is a
//! `MatchCase` under a type lambda over the type variables its pattern binds.

use super::Typer;
use crate::ctx::{Ctx, Level, LevelId, Mode};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::flags::CASE;
use syntax::ast::{List, NodeId, TName, Tree};
use syntax::config::SourceVersion;
use tasty::{ANY, Kind, NOTHING, NameId, SymbolId, Type, TypeId};

/// A typed case of a match type.
struct TypedCase {
    /// The case's type, a type lambda over its type variables if it binds any.
    case: TypeId,
    body: TypeId,
    /// The type variables the pattern binds.
    captures: Vec<SymbolId>,
    /// The pattern's and the body's type trees, if both are kept as written.
    trees: Option<(TNodeId, TNodeId)>,
}

impl Typer<'_> {
    pub fn typed_match_type_tree(
        &mut self,
        id: NodeId,
        (bound, selector, cases): (Option<NodeId>, NodeId, List),
        ctx: Ctx,
    ) -> TNodeId {
        let bound_tree = bound.map(|b| self.typed_type(b, ctx));
        let bound = bound_tree.map(|b| self.tpd.tpe(b));
        bound.inspect(|&b| self.complete_type_members(b));
        let selector = self.typed_type(selector, ctx);
        let scrutinee = self.tpd.tpe(selector);
        if self.type_arity(scrutinee) > 0 {
            return self.unsupported(id, "higher-kinded match type scrutinee");
        }
        let mut case_types = Vec::new();
        let mut case_trees = Some(Vec::new());
        let (mut lub, mut provisional) = (NOTHING, false);
        for c in self.ast.items(cases).to_vec() {
            let Tree::CaseDef { pat, guard: None, body } = *self.ast.tree(c) else {
                return self.unsupported(c, "match type case");
            };
            let Some(typed) = self.typed_type_case(pat, (body, bound), ctx) else {
                return self.unsupported(c, "match type case");
            };
            let TypedCase { case, body, captures, trees } = typed;
            if !self.u.is_reducible_case(case) {
                return self.unsupported(c, "match type pattern outside the subset");
            }
            if bound.is_some_and(|b| !self.u.is_subtype(body, b)) {
                return self.unsupported(c, "match type case body outside the bound");
            }
            if lub != ANY {
                let avoided = self.types().avoid_captures(body, &captures, 1);
                provisional = self.is_provisional_type(body);
                lub = if provisional { ANY } else { self.u.lub(lub, avoided) };
            }
            case_types.push(case);
            let span = self.ast.span(c);
            case_trees = case_trees.zip(trees).map(|(mut all, (pat, body))| {
                all.push(self.tpd.node(T::CaseDef { pat, guard: None, body }, span, None, None));
                all
            });
        }
        if bound.is_none() && lub != ANY && self.source_version == SourceVersion::V3_6.migrating_variant() {
            return self.unsupported(id, "inferred match type bound under 3.6-migration");
        }
        let bound_tree = match bound_tree {
            Some(b) => Some(b),
            None => (!provisional).then(|| self.type_tree(lub, self.ast.span(id), true)),
        };
        let bound = bound.unwrap_or(lub);
        let tpe = self.u.intern_match(bound, scrutinee, &case_types);
        let tpe = self.u.try_normalize(tpe).unwrap_or(tpe);
        match (bound_tree, case_trees) {
            (Some(bound), Some(cases)) => {
                let tree = T::MatchTypeTree { bound, selector, cases: self.tpd.list(&cases) };
                self.tpd.node(tree, self.ast.span(id), Some(tpe), None)
            }
            _ => self.type_tree(tpe, self.ast.span(id), false),
        }
    }

    /// Types case `pat => body`, a match type body without a bound bounded by `outer`; `None` if
    /// the case does not type.
    fn typed_type_case(
        &mut self,
        pat: NodeId,
        (body, outer): (NodeId, Option<TypeId>),
        ctx: Ctx,
    ) -> Option<TypedCase> {
        let level = self.levels.push(Some(ctx.level), Level::Scope(Vec::new()));
        let cctx = Ctx { level, ..ctx };
        let first = self.u.next_symbol();
        for v in self.type_variables(pat) {
            self.capture_symbol(&v, ctx, Some(level));
        }
        let (pat, pat_tree) = match *self.ast.tree(pat) {
            Tree::Ident { name } if self.text(name.name) == nme::WILDCARD => {
                let name = self.fresh_name(self.ast.span(pat), "_$");
                let text = self.text(name).to_owned();
                let sym = self.capture_symbol(&text, ctx, None);
                let wildcard = TName { name: self.name(nme::WILDCARD), is_type: true };
                let tree = self.tpd.node(T::Ident { name: wildcard }, self.ast.span(pat), Some(ANY), None);
                (self.u.intern_type(Type::Sym(None, sym)), Some(tree))
            }
            _ => {
                let pat = self.typed_type(pat, cctx.with_mode(ctx.mode.with(Mode::PATTERN_TYPE)));
                if self.is_error(pat) {
                    return None;
                }
                (self.tpd.tpe(pat), Some(pat))
            }
        };
        let mut captures: Vec<SymbolId> = Vec::new();
        self.u.map_type(pat, &mut |u, part| {
            if let Some(s) = u.sym_of(part)
                && s.0 >= first.0
                && u.symbol(s).kind == Kind::Type
                && u.symbol(s).tree.is_none()
                && !captures.contains(&s)
            {
                captures.push(s);
            }
            None
        });
        self.bound_captures(pat, &captures);
        if let Some(tree) = pat_tree {
            self.bind_captures(tree, &captures);
        }
        let unbounded = matches!(self.ast.tree(body), Tree::MatchTypeTree { bound: None, .. });
        let body_tree = self.typed_type(body, cctx);
        if self.is_error(body_tree) {
            return None;
        }
        let mut body = self.tpd.tpe(body_tree);
        let mut trees = pat_tree.map(|p| (p, body_tree));
        if let Some(bound) = outer.filter(|_| unbounded)
            && let Type::Match { scrutinee, cases, .. } = *self.u.ty(body)
        {
            body = self.u.intern_type(Type::Match { bound, scrutinee, cases });
            trees = None;
        }
        let case = self.u.intern_type(Type::MatchCase(pat, body));
        if captures.is_empty() {
            return Some(TypedCase { case, body, captures, trees });
        }
        let binder = self.syms.fresh_binder();
        let params: Vec<(NameId, TypeId)> =
            captures.iter().map(|&s| (self.u.interned_name(s), self.u.info(s))).collect();
        let result = self.u.map_type(case, &mut |u, t| {
            let i = captures.iter().position(|&c| Some(c) == u.sym_of(t))?;
            Some(u.intern_type(Type::Param(binder, i as u32)))
        });
        Some(TypedCase { case: self.u.intern_lambda(binder, &params, result), body, captures, trees })
    }

    /// Makes each reference to one of `captures` in pattern type tree `tree` the type variable's
    /// definition, `t @ _` bounded as the variable.
    fn bind_captures(&mut self, tree: TNodeId, captures: &[SymbolId]) {
        let node = self.tpd.get(tree);
        if let (&T::Ident { name }, Some(sym)) = (&node.tree, node.sym)
            && captures.contains(&sym)
        {
            let (span, bounds) = (node.span, self.u.info(sym));
            let wildcard = TName { name: self.name(nme::WILDCARD), is_type: false };
            let body = self.tpd.node(T::Ident { name: wildcard }, span, Some(bounds), None);
            let node = self.tpd.get_mut(tree);
            (node.tree, node.tpe) = (T::Bind { name, body }, Some(bounds));
            return;
        }
        for c in self.tpd.children(tree).into_iter().collect::<Vec<_>>() {
            self.bind_captures(c, captures);
        }
    }

    /// A type variable `name` of a match type case, unbounded, entered in `level` if given.
    fn capture_symbol(&mut self, name: &str, ctx: Ctx, level: Option<LevelId>) -> SymbolId {
        let sym = self.syms.define(self.u, name, Kind::Type, ctx.owner, CASE);
        let bounds = self.u.intern_type(Type::Bounds(NOTHING, ANY));
        self.u.set_info(sym, bounds);
        if let Some(level) = level {
            self.levels.enter(level, name, sym);
        }
        sym
    }

    /// The names of the type variables pattern `pat` binds: its lower-case type identifiers; a
    /// repeated one is reported.
    fn type_variables(&mut self, pat: NodeId) -> Vec<String> {
        let idents =
            self.ast.subtrees(pat, &|a, n| matches!(a.tree(n), Tree::Ident { name } if name.is_type));
        let mut names = Vec::new();
        for i in idents {
            let Tree::Ident { name } = *self.ast.tree(i) else { continue };
            let text = self.text(name.name).to_owned();
            if !text.starts_with(|c: char| c.is_lowercase()) {
                continue;
            }
            if names.contains(&text) {
                self.error_at(self.ast.span(i), super::errors::duplicate_bind(&text));
            } else {
                names.push(text);
            }
        }
        names
    }
}
