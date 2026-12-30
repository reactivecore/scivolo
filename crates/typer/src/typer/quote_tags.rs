// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/staging/HealType.scala
//! The given `Type[T]` of each type `T` of level 0 a quote refers to (dotty's `tryHeal`), which
//! the lowering's `PickleQuotes` makes the quote's tags.

use super::Typer;
use crate::ctx::{Ctx, Mode};
use crate::defn::type_ref;
use crate::tpd::{TNodeId, TaggedType, Tree as T, tagged_type};
use rustc_hash::FxHashSet;
use syntax::ast::flags::{CASE, GIVEN};
use tasty::{Kind, SymbolId, Type, TypeVars};

impl Typer<'_> {
    /// Records the tags of quote `quote` of body `body`, typed at level 0 in `ctx`: for each abstract
    /// type `T` or `p.T` (`tagged_type`) not static and defined outside the quote that a type in
    /// the body outside its splices refers to, also through aliases and in the bounds of a type
    /// variable still open, the stable path a search for its `Type[T]` finds.
    pub fn record_quote_tags(&mut self, quote: TNodeId, body: TNodeId, ctx: Ctx) {
        let (mut todo, mut defined, mut used) = (vec![body], FxHashSet::default(), Vec::new());
        while let Some(t) = todo.pop() {
            let node = self.tpd.get(t);
            if matches!(node.tree, T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. } | T::Bind { .. }) {
                defined.extend(node.sym);
            }
            let mut types: Vec<_> = node.tpe.into_iter().map(|t| self.zonk(t)).collect();
            let mut open = FxHashSet::default();
            while let Some(tpe) = types.pop() {
                if let Some(v) = self.u.var(tpe) {
                    if open.insert(v) {
                        let (lo, hi) = self.constraint.bounds(v);
                        types.extend([lo, hi].map(|t| self.zonk(t)));
                    }
                    continue;
                }
                self.u.map_type(tpe, &mut |u, x| {
                    let alias = u.quoted_alias(x).filter(|&a| !u.is_match(a));
                    if alias.is_none()
                        && let Some(tagged) = tagged_type(u, x)
                        && !used.iter().any(|(t, _): &(TaggedType, _)| t.tpe == tagged.tpe)
                    {
                        used.push((tagged, x));
                    }
                    types.extend(alias);
                    None
                });
            }
            if !self.is_splice(t) {
                todo.extend(self.tpd.children(t).iter().rev());
            }
        }
        let Some(class) = self.resolve_full_name("scala.quoted.Type", true) else { return };
        let mut tags = Vec::new();
        for (tagged, arg) in used {
            let mut owners = std::iter::successors(Some(tagged.root), |&o| self.u.symbol(o).owner);
            if owners.any(|o| defined.contains(&o)) || !self.is_level_zero_type(tagged.sym) {
                continue;
            }
            let tycon = type_ref(self.u, class);
            let pt = self.u.intern_applied(tycon, &[arg]);
            let found = self.implicit_arg(pt, self.tpd.span(body), ctx, 0).map(|tag| self.tpd.tpe(tag));
            match (found, self.tpd.pattern_given(tagged.sym)) {
                (Ok(path), _) if self.u.sym_of(path).is_some_and(|t| self.u.symbol(t).kind.is_term()) => {
                    tags.push((tagged.tpe, path))
                }
                (_, Some(given)) => tags.push((tagged.tpe, self.u.intern_type(Type::Sym(None, given)))),
                _ => {}
            }
        }
        if !tags.is_empty() {
            self.tpd.set_quote_tags(quote, tags);
        }
    }

    /// Records the tags of quote pattern `pattern` of body `body` at level 0 in `ctx`, and for
    /// each of its type variables `bindings` the given `t$givenN: Type[t]` its encoding binds
    /// (dotty's `QuotePatterns.encode`); the tags are searched outside the pattern.
    pub fn record_pattern_givens(&mut self, pattern: TNodeId, body: TNodeId, bindings: &[TNodeId], ctx: Ctx) {
        let searching = ctx.with_mode(ctx.mode.without(Mode::PATTERN).without(Mode::QUOTED_PATTERN));
        self.record_quote_tags(pattern, body, searching);
        let Some(class) = self.resolve_full_name("scala.quoted.Type", true) else { return };
        for &b in bindings {
            let Some(t) = self.tpd.sym(b) else { continue };
            let under = self.u.symbol(t).name.clone();
            let name = self.fresh_name(self.tpd.span(b), &under, names::name_kinds::PAT_MAT_GIVEN_VAR);
            let name = self.names.text(name).to_owned();
            let given = self.syms.define(self.u, self.names, &name, Kind::Val, ctx.owner, GIVEN.or(CASE));
            let arg = self.u.intern_type(Type::Sym(None, t));
            let tycon = type_ref(self.u, class);
            let info = self.u.intern_applied(tycon, &[arg]);
            self.u.set_info(given, info);
            self.tpd.set_pattern_given(t, given);
        }
    }

    /// `applied`, a type application of method `fun`, with its tags recorded if it is a type
    /// quote `scala.quoted.Type.of[T]` at level 0 in `ctx`.
    pub fn with_type_quote_tags(&mut self, applied: TNodeId, fun: Option<&str>, ctx: Ctx) -> TNodeId {
        if ctx.staging == 0
            && fun == Some("scala.quoted.Type$.of")
            && let T::TypeApply { args, .. } = *self.tpd.tree(applied)
            && let &[body] = self.tpd.items(args)
        {
            self.record_quote_tags(applied, body, ctx);
        }
        applied
    }

    /// Records the tags of implicit argument `tree` in `ctx` if it is a type quote
    /// `Type.of[T](quotes)`.
    pub fn record_implicit_type_quote(&mut self, tree: TNodeId, ctx: Ctx) {
        let T::Apply { fun, .. } = *self.tpd.tree(tree) else { return };
        let T::TypeApply { fun: of, .. } = *self.tpd.tree(fun) else { return };
        let name = self.tpd.sym(of).map(|s| self.u.full_name(s));
        self.with_type_quote_tags(fun, name.as_deref(), ctx);
    }

    /// The body of `quote(body).apply(quotes)`.
    pub fn quote_body(&self, applied: TNodeId) -> Option<TNodeId> {
        let T::Apply { fun, .. } = *self.tpd.tree(applied) else { return None };
        let T::Select { qualifier, .. } = *self.tpd.tree(fun) else { return None };
        let T::Apply { args, .. } = *self.tpd.tree(qualifier) else { return None };
        self.tpd.items(args).first().copied()
    }

    /// Whether `t` calls `scala.quoted.runtime.Expr.splice`.
    pub fn is_splice(&self, t: TNodeId) -> bool {
        let T::Apply { fun, .. } = *self.tpd.tree(t) else { return false };
        let m = self.tpd.meth_part(fun);
        self.tpd.sym(m).is_some_and(|s| self.is_staging_method(s) && self.u.symbol(s).name == "splice")
    }

    /// Whether `s` is an abstract type that is not static.
    fn is_level_zero_type(&mut self, s: SymbolId) -> bool {
        matches!(self.u.symbol(s).kind, Kind::Type | Kind::TypeParam)
            && !self.u.is_static_symbol(s)
            && self.u.alias_of(s).is_none()
    }
}
