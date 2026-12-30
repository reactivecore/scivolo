// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! A context function value applied to its implicit arguments (dotty's `adaptNoArgsOther`).

use super::{Pt, Refusal, Typer};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// Expands `tree`, a method with a `using` clause, to a closure of context function type `pt`, as
    /// `need` with `def need(using Ctx): Int` to `(x: Ctx) ?=> need` for `Ctx ?=> Int`, in the inlining
    /// phase, where `contextual_function` makes none; `None` elsewhere or for a `pt` with other
    /// parameters (dotty's `adaptNoArgsUnappliedMethod`).
    pub fn expanded_contextual(&mut self, tree: TNodeId, pt: Pt, ctx: Ctx) -> Option<TNodeId> {
        let Pt::Type(p) = pt else { return None };
        if !ctx.after_typer || ctx.mode.is(Mode::PATTERN) || !self.is_context_function_type(p) {
            return None;
        }
        let (_, formals) = self.as_context_function(p).ok()??;
        let tpe = self.tpd.tpe(tree);
        let info = self.method_info(tpe).unwrap_or(tpe);
        let params = self.u.method(info)?.param_types();
        let fits = params.len() == formals.len()
            && formals.into_iter().zip(params).all(|(formal, param)| self.conforms(formal, param));
        if !fits {
            return None;
        }

        let id = self.spliced(tree);
        self.wrapped_contextual(id, p, ctx)
    }

    /// `tree`, a value of a context function type, applied to the implicit arguments of its
    /// `apply` for `pt`, inside a context closure `(using x: A) => tree.apply(x)` if `pt` is a
    /// context function type itself; `None` if it is no such value or in the inlining phase, where
    /// dotty inserts no `apply`, as for the code of `typeChecks` in a non-transparent inline method.
    pub fn context_function_applied(
        &mut self,
        tree: TNodeId,
        pt: Pt,
        ctx: Ctx,
    ) -> Option<Result<TNodeId, Refusal>> {
        let type_tree = self.tpd.sym(tree).is_some_and(|s| self.u.is_type_symbol(s))
            || matches!(self.tpd.tree(tree), T::Select { name, .. } if name.is_type);
        if ctx.after_typer
            || ctx.mode.is(Mode::PATTERN)
            || ctx.mode.is(Mode::ASSIGNMENT_LHS.with(Mode::SINGLETON_REF))
            || type_tree
            || self.is_closure_tree(tree)
            || self.is_repl_show(ctx.owner)
        {
            return None;
        }
        let tpe = self.tpd.tpe(tree);
        if !self.completing_types(|t| t.takes_context_arguments(tpe)) {
            return None;
        }
        let tree = self.inlined_transparent(tree, Pt::Any, ctx).unwrap_or(tree);
        if let Pt::Type(p) = pt
            && self.is_context_function_type(p)
        {
            let (apply, _) = self.apply_selection(tree);
            return Some(Ok(self.typed(apply, pt, ctx)));
        }
        let span = self.tpd.span(tree);
        let receiver_call = self.is_extension_receiver_call(tree);
        if receiver_call {
            self.tpd.get_mut(tree).span = span.to_synthetic();
        }
        let applied = self.with_apply(tree, Pt::Any, ctx).map(|apply| self.adapt(apply, pt, ctx));
        if let Ok(t) = applied
            && receiver_call
            && self.tpd.span(t).start() == span.start()
            && self.tpd.span(t).end() == span.end()
        {
            self.tpd.get_mut(t).span = span;
        }
        Some(applied)
    }

    /// Whether `s` is the method whose result the REPL prints for a value `x`, `def x$show = x`.
    fn is_repl_show(&self, s: SymbolId) -> bool {
        let sym = self.u.symbol(s);
        sym.name.ends_with(nme::REPL_SHOW_SUFFIX)
            && sym.owner.is_some_and(|o| self.u.symbol(o).name.starts_with(nme::REPL_SESSION_LINE))
    }

    /// Whether a value of type `t` is one of a context function type, an alias of it dealiased.
    fn takes_context_arguments(&mut self, t: TypeId) -> bool {
        let wide = self.u.widen(t);
        if self.context_function_parts(wide).is_some() {
            return true;
        }
        let wide = self.u.dealias(wide);
        self.dependent_context_function(wide).is_some() || self.erased_context_function(wide).is_some()
    }

    /// Whether `t` applies an extension method to its receiver only, written as a selection `x.m`
    /// of the method (dotty's `extMethodApply` under `typedSelect`).
    fn is_extension_receiver_call(&self, t: TNodeId) -> bool {
        let T::Apply { fun, args } = *self.tpd.tree(t) else { return false };
        let fun = match *self.tpd.tree(fun) {
            T::TypeApply { fun, .. } => fun,
            _ => fun,
        };
        let selected = self
            .tpd
            .items(args)
            .first()
            .is_some_and(|&r| self.tpd.span(r).start() < self.tpd.span(fun).start());
        selected
            && !matches!(self.tpd.tree(fun), T::Apply { .. })
            && self.tpd.sym(fun).is_some_and(|m| self.u.symbol(m).flags.has(tasty::tags::EXTENSION))
    }

    /// Whether typed tree `t` is a closure, possibly in blocks (dotty's `isContextualClosure` of a
    /// context function value).
    pub fn is_closure_tree(&self, t: TNodeId) -> bool {
        match *self.tpd.tree(t) {
            T::Closure { .. } => true,
            T::Block { stats, expr } => {
                matches!(self.tpd.tree(expr), T::Closure { .. })
                    || self.tpd.items(stats).is_empty() && self.is_closure_tree(expr)
            }
            _ => false,
        }
    }
}
