// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//! The contexts of the inline calls of a unit read from TASTy, or in the expansion of a transparent
//! call, rebuilt from the trees around them.

use super::Typer;
use crate::ctx::{Ctx, Level};
use crate::inlining::import_selectors;
use crate::tpd::{List, TNodeId, Tree as T};
use tasty::SymbolId;
use tasty::tags::{INLINE, MACRO};

/// The inline calls a walk records the contexts of.
#[derive(Clone, Copy, PartialEq)]
enum Calls {
    /// All, outside the expansions of the typer.
    All,
    /// Those that have a context, also in expansions.
    Known,
}

impl Typer<'_> {
    /// Records the context of each inline call of unit `root` read from TASTy, as the typer of its
    /// source had it (ADR 0149): the root imports, then around the call each package clause and
    /// class body (their members), the imports before it in a statement list, the definitions of
    /// an enclosing block, the parameters of an enclosing method and the bindings of an enclosing
    /// case, the owner its innermost definition. Not recorded, so a search there stays refused:
    /// calls in a class's parents or constructor, in a secondary constructor, and in a quote
    /// pattern. An `Inlined` tree, a transparent inline call the typer expanded, gets the context
    /// of its call, which the calls in it without one of their own expand in.
    pub fn record_tasty_call_ctxs(&mut self, root: TNodeId) {
        let ctx = Ctx::root(self);
        self.call_ctxs_in(root, ctx, Calls::All);
    }

    /// Gives the inline calls that have a context, in the expansion `t` of a transparent call in
    /// `ctx`, the scopes and the owner around them in `t`, where a macro may have copied, dropped
    /// or added definitions, as the `given` of `vals { given Name = n; named }` (dotty's
    /// `TreeMapWithImplicits`, by which its `Inlining` phase finds them), but not those of the body
    /// of an inline method around its argument.
    pub fn rescope_calls(&mut self, t: TNodeId, ctx: Ctx) {
        self.call_ctxs_in(t, ctx, Calls::Known);
    }

    /// Records the context `ctx` of `call`, if it is an inline call; only its scopes and owner in
    /// one of the `Known` calls.
    fn call_ctx_at(&mut self, call: TNodeId, ctx: Ctx, calls: Calls) {
        if calls == Calls::All {
            self.record_inline_call(call, ctx);
        } else if let Some(own) = self.inline_ctxs.get_mut(&call) {
            (own.level, own.owner) = (ctx.level, ctx.owner);
        }
    }

    /// Records the contexts of the inline calls in `t`, which is in `ctx`.
    fn call_ctxs_in(&mut self, t: TNodeId, ctx: Ctx, calls: Calls) {
        match *self.tpd.tree(t) {
            T::PackageDef { pid, stats } => {
                let Some(pkg) = self.tpd.sym(pid) else { return };
                let level = self.levels.push(Some(ctx.level), Level::Members(pkg));
                self.stats_ctxs(stats, Ctx { owner: pkg, level, ..ctx }, calls);
            }
            T::TypeDef { rhs, .. } => {
                let T::Template { body, .. } = *self.tpd.tree(rhs) else { return };
                let Some(cls) = self.tpd.sym(t) else { return };
                let cctx = self.class_ctx(cls, ctx);
                self.stats_ctxs(body, cctx, calls);
            }
            T::DefDef { paramss, rhs, .. } => {
                let Some(meth) = self.tpd.sym(t).filter(|&m| !self.u.is_constructor(m)) else { return };
                let clauses = self.tpd.clause_items(paramss).to_vec();
                let params: Vec<TNodeId> = clauses.iter().flat_map(|&c| self.tpd.items(c).to_vec()).collect();
                let mctx = self.within_defs(Ctx { owner: meth, ..ctx }, &params);
                if let Some(rhs) = rhs {
                    self.call_ctxs_in(rhs, mctx, calls);
                }
            }
            T::ValDef { rhs, .. } => {
                let (Some(v), Some(rhs)) = (self.tpd.sym(t), rhs) else { return };
                self.call_ctxs_in(rhs, Ctx { owner: v, ..ctx }, calls);
            }
            T::Block { stats, expr } => {
                let defs = self.tpd.items(stats).to_vec();
                let bctx = self.within_defs(ctx, &defs);
                let after = self.stats_ctxs(stats, bctx, calls);
                self.call_ctxs_in(expr, after, calls);
            }
            T::CaseDef { pat, guard, body } => {
                let mut binds = Vec::new();
                self.binds_in(pat, &mut binds);
                let level = self.levels.push(Some(ctx.level), Level::Scope(binds));
                let cctx = Ctx { level, ..ctx };
                self.call_ctxs_in(pat, ctx, calls);
                for c in guard.into_iter().chain([body]) {
                    self.call_ctxs_in(c, cctx, calls);
                }
            }
            T::Inlined { call, bindings, expansion } => {
                let parts: Vec<TNodeId> =
                    self.tpd.items(bindings).iter().copied().chain([expansion]).collect();
                self.expansion_ctxs(call, &parts, (ctx, calls));
            }
            T::QuotePattern { .. } | T::SplicePattern { .. } => {}
            _ => {
                self.call_ctx_at(t, ctx, calls);
                for c in self.tpd.children(t) {
                    self.call_ctxs_in(c, ctx, calls);
                }
            }
        }
    }

    /// Records the context of `call`, expanded into `parts`, or of the known calls in it and `parts`.
    fn expansion_ctxs(&mut self, call: Option<TNodeId>, parts: &[TNodeId], (ctx, calls): (Ctx, Calls)) {
        if calls == Calls::All {
            if let Some(call) = call.filter(|_| self.enclosing_inline(ctx.owner).is_none()) {
                self.inline_ctxs.insert(call, ctx);
            }
            return;
        }
        if let Some(call) = call {
            self.call_ctx_at(call, ctx, calls);
        }
        let of_body = call.is_some_and(|c| self.is_inline_body(c));
        for &c in parts {
            match of_body {
                true => self.argument_ctxs_in(c, ctx),
                false => self.call_ctxs_in(c, ctx, calls),
            }
        }
    }

    /// Whether inline call `call` expands to the body of a method, not to the result of a macro.
    fn is_inline_body(&self, call: TNodeId) -> bool {
        let method = self.tpd.sym(self.tpd.meth_part(call)).map(|s| self.u.symbol(s).flags);
        method.is_some_and(|flags| flags.has(INLINE) && !flags.has(MACRO))
    }

    /// Gives the known inline calls in the arguments and macro results in `t`, the body of an
    /// inline method called in `ctx`, the scopes around the call, without the givens of the body
    /// (upstream bug 66).
    fn argument_ctxs_in(&mut self, t: TNodeId, ctx: Ctx) {
        match *self.tpd.tree(t) {
            T::Inlined { call: None, .. } => self.call_ctxs_in(t, ctx, Calls::Known),
            T::Inlined { call: Some(call), .. } if !self.is_inline_body(call) => {
                self.call_ctxs_in(t, ctx, Calls::Known);
            }
            _ => {
                for c in self.tpd.children(t) {
                    self.argument_ctxs_in(c, ctx);
                }
            }
        }
    }

    /// Records the contexts of the inline calls of statements `stats` in `ctx`, each import in
    /// the context of the statements after it (dotty's `mapStatements`); the context after them.
    fn stats_ctxs(&mut self, stats: List, mut ctx: Ctx, calls: Calls) -> Ctx {
        for s in self.tpd.items(stats).to_vec() {
            match *self.tpd.tree(s) {
                T::Import { expr, selectors, export: false } => {
                    let selectors = import_selectors(&self.tpd, self.names, selectors);
                    let qual = self.tpd.tpe(expr);
                    ctx = self.typed_import_ctx(ctx, (qual, expr), selectors);
                }
                T::Import { .. } => {}
                _ => self.call_ctxs_in(s, ctx, calls),
            }
        }
        ctx
    }

    /// `ctx` inside a scope of the terms and types definitions `defs` define, by name.
    fn within_defs(&mut self, ctx: Ctx, defs: &[TNodeId]) -> Ctx {
        let is_def = |t: &T| matches!(t, T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. });
        let entries: Vec<(String, SymbolId)> = (defs.iter())
            .filter(|&&d| is_def(self.tpd.tree(d)))
            .filter_map(|&d| self.tpd.sym(d))
            .map(|s| (self.u.symbol(s).name.clone(), s))
            .collect();
        let level = self.levels.push(Some(ctx.level), Level::Scope(entries));
        Ctx { level, ..ctx }
    }

    /// Adds the names and symbols pattern `t` binds to `found`.
    fn binds_in(&self, t: TNodeId, found: &mut Vec<(String, SymbolId)>) {
        if let (T::Bind { .. }, Some(s)) = (self.tpd.tree(t), self.tpd.sym(t)) {
            found.push((self.u.symbol(s).name.clone(), s));
        }
        for c in self.tpd.children(t) {
            self.binds_in(c, found);
        }
    }
}
