// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//! The contexts of the inline calls in the expansion of a transparent call.

use super::Typer;
use crate::ctx::{Ctx, Level, LevelId};
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::FxHashMap;
use tasty::tags::{GIVEN, IMPLICIT, INLINE, MACRO};

/// The contexts of inline calls by call.
type CallCtxs = FxHashMap<TNodeId, Ctx>;

/// The inline calls a walk records the contexts of.
pub enum Calls<'c> {
    /// All, outside the expansions of the typer.
    All,
    /// Those that have a context, in all scopes around them, for the map.
    Placed(&'c mut CallCtxs),
    /// Those that have a context, without the scopes of the bodies of inline methods around their
    /// arguments, given the context of each call in all scopes around it.
    Arguments(&'c CallCtxs),
}

impl Typer<'_> {
    /// Gives the inline calls that have a context, in the expansion `t` of a transparent call in
    /// `ctx`, the scopes and the owner around them in `t`, where a macro may have copied, dropped
    /// or added definitions, as the `given` of `vals { given Name = n; named }` (dotty's
    /// `TreeMapWithImplicits`, by which its `Inlining` phase finds them). A call in an argument of
    /// an inline method does not see the givens of the method's body (upstream bug 66), unless
    /// one it saw where it was written is gone, as the parameter of context function argument
    /// `named` of `inline def in(inline f: Name ?=> String) = { given Name = n; f }`.
    pub fn rescope_calls(&mut self, t: TNodeId, ctx: Ctx) {
        let mut placed = CallCtxs::default();
        self.call_ctxs_in(t, ctx, &mut Calls::Placed(&mut placed));
        if !placed.is_empty() {
            self.call_ctxs_in(t, ctx, &mut Calls::Arguments(&placed));
        }
    }

    /// Records the context `ctx` of `call`, if it is an inline call; only its scopes and owner if
    /// `calls` are those that have a context.
    pub fn call_ctx_at(&mut self, call: TNodeId, ctx: Ctx, calls: &mut Calls) {
        if let Calls::All = calls {
            return self.record_inline_call(call, ctx);
        }
        let Some(&own) = self.inline_ctxs.get(&call) else { return };
        let around = match calls {
            Calls::Placed(placed) => {
                placed.insert(call, ctx);
                return;
            }
            Calls::Arguments(placed) if self.lost_implicits(own.level, ctx.level) => {
                placed.get(&call).copied().unwrap_or(ctx)
            }
            _ => ctx,
        };
        self.inline_ctxs.insert(call, Ctx { level: around.level, owner: around.owner, ..own });
    }

    /// Whether an import or a given or implicit definition of the scopes from `own` outward has
    /// none of its name in those from `new` outward.
    fn lost_implicits(&self, own: LevelId, new: LevelId) -> bool {
        let mut found = self.implicit_names(new);
        !self.implicit_names(own).into_iter().all(|name| {
            let at = found.iter().position(|f| *f == name);
            at.map(|i| found.swap_remove(i)).is_some()
        })
    }

    /// Lists the names of the givens and implicits of the scopes from `level` outward, `None` for
    /// each import.
    fn implicit_names(&self, level: LevelId) -> Vec<Option<&str>> {
        let mut names = Vec::new();
        for l in std::iter::successors(Some(level), |&l| self.levels.outer(l)) {
            match self.levels.get(l) {
                Level::Scope(entries) => names.extend(entries.iter().filter_map(|(name, s)| {
                    let flags = self.u.symbol(*s).flags;
                    (flags.has(GIVEN) || flags.has(IMPLICIT)).then_some(Some(name.as_str()))
                })),
                Level::Import(_) => names.push(None),
                Level::Members(_) => {}
            }
        }
        names
    }

    /// Records the context of `call`, expanded into `expansion` with `bindings`, or of the calls
    /// in all three that have one.
    pub fn expansion_ctxs(
        &mut self,
        call: Option<TNodeId>,
        (bindings, expansion): (&[TNodeId], TNodeId),
        ctx: Ctx,
        calls: &mut Calls,
    ) {
        if let Calls::All = calls {
            if let Some(call) = call.filter(|_| self.enclosing_inline(ctx.owner).is_none()) {
                self.inline_ctxs.insert(call, ctx);
            }
            return;
        }
        if let Some(call) = call {
            self.call_ctx_at(call, ctx, calls);
        }
        for &binding in bindings {
            self.call_ctxs_in(binding, ctx, calls);
        }
        match calls {
            Calls::Arguments(_) if call.is_some_and(|c| self.is_inline_body(c)) => {
                self.argument_ctxs_in(expansion, ctx, calls);
            }
            _ => self.call_ctxs_in(expansion, ctx, calls),
        }
    }

    /// Whether inline call `call` expands to the body of a method, not to the result of a macro.
    fn is_inline_body(&self, call: TNodeId) -> bool {
        let method = self.tpd.sym(self.tpd.meth_part(call)).map(|s| self.u.symbol(s).flags);
        method.is_some_and(|flags| flags.has(INLINE) && !flags.has(MACRO))
    }

    /// Records the contexts of the inline calls in the arguments and macro results in `t`, the body
    /// of an inline method called in `ctx`.
    fn argument_ctxs_in(&mut self, t: TNodeId, ctx: Ctx, calls: &mut Calls) {
        match *self.tpd.tree(t) {
            T::Inlined { call: None, .. } => self.call_ctxs_in(t, ctx, calls),
            T::Inlined { call: Some(call), .. } if !self.is_inline_body(call) => {
                self.call_ctxs_in(t, ctx, calls);
            }
            _ => {
                for c in self.tpd.children(t) {
                    self.argument_ctxs_in(c, ctx, calls);
                }
            }
        }
    }
}
