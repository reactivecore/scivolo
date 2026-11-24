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
    /// Types match type `selector match { cases }` with its written `bound`, expected to conform
    /// to `pt`, the bound of the match type a nested one is a case of (dotty's
    /// `typedMatchTypeTree`). Its bound is the written one, else its case bodies' lub, else (a
    /// case still being completed) `pt`, else `Any`; case bodies conform to the written bound
    /// or `pt`. Refuses a higher-kinded scrutinee, a guard, a pattern outside the reducible
    /// subset, a body outside the bound, an inferred bound but `Any` under 3.6-migration.
    pub fn typed_match_type_tree(
        &mut self,
        id: NodeId,
        (bound, selector, cases): (Option<NodeId>, NodeId, List),
        pt: Option<TypeId>,
        ctx: Ctx,
    ) -> TNodeId {
        let bound_tree = bound.map(|b| self.typed_type(b, ctx));
        let bound = bound_tree.map(|b| self.tpd.tpe(b));
        bound.inspect(|&b| self.complete_type_members(b));
        let outer = bound.or(pt);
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
            let Some(typed) = self.typed_type_case(pat, (body, outer), ctx) else {
                return self.unsupported(c, "match type case");
            };
            let TypedCase { case, body, captures, trees } = typed;
            if !self.u.is_reducible_case(case) {
                return self.unsupported(c, "match type pattern outside the subset");
            }
            if outer.is_some_and(|b| !self.u.is_subtype(body, b)) {
                return self.unsupported(c, "match type case body outside the bound");
            }
            provisional |= self.is_provisional_type(body);
            if !provisional && lub != ANY {
                let avoided = self.types().avoid_captures(body, &captures, 1);
                lub = self.u.lub(lub, avoided);
            }
            case_types.push(case);
            case_trees = case_trees.zip(trees).map(|(mut all, (pat, body))| {
                all.push(self.tpd.node(T::CaseDef { pat, guard: None, body }, self.ast.span(c), None, None));
                all
            });
        }
        let lub = (!provisional).then_some(lub);
        let inferred = bound.is_none() && lub.is_some_and(|l| l != ANY);
        if inferred && self.source_version == SourceVersion::V3_6.migrating_variant() {
            return self.unsupported(id, "inferred match type bound under 3.6-migration");
        }
        let span = self.ast.span(id);
        let bound_tree = bound_tree.or_else(|| match lub {
            Some(lub) => Some(self.type_tree(lub, span.start_pos(), true)),
            None => pt.map(|pt| self.type_tree(pt, span.start_pos(), false)),
        });
        let bound = bound.or(lub).or(pt).unwrap_or(ANY);
        let tpe = self.u.intern_match(bound, scrutinee, &case_types);
        let tpe = self.u.try_normalize(tpe).unwrap_or(tpe);
        let Some(cases) = case_trees else { return self.type_tree(tpe, span, false) };
        let tree = T::MatchTypeTree { bound: bound_tree, selector, cases: self.tpd.list(&cases) };
        self.tpd.node(tree, span, Some(tpe), None)
    }

    /// Types case `pat => body` of a match type bounded by `outer`, a nested match type without
    /// a bound expected to conform to `outer`; `None` if the case does not type.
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
        let mut inner = body;
        while let Tree::Parens { t } = *self.ast.tree(inner) {
            inner = t;
        }
        let body_tree = match *self.ast.tree(inner) {
            Tree::MatchTypeTree { bound: None, selector, cases } => {
                self.typed_match_type_tree(inner, (None, selector, cases), outer, cctx)
            }
            _ => self.typed_type(body, cctx),
        };
        if self.is_error(body_tree) {
            return None;
        }
        let body = self.tpd.tpe(body_tree);
        let trees = pat_tree.map(|p| (p, body_tree));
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
