// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inlines.scala
//! One inline call replaced by its expansion: the operations of `scala.compiletime` reduced, any
//! other call by an `Inlined` tree of its body (dotty's `Inlines.inlineCall`, `InlineCall.expand`).

use super::{Inlining, Unsupported, expand};
use crate::tpd::{Mark, TNodeId, Tree as T};
use syntax::ast::Span;
use tasty::tags::{INLINE, TRANSPARENT};
use tasty::{Kind, OpaqueView, SymbolId, Type, TypeId};

impl Inlining<'_> {
    /// Call `call`, owned by `owner`, of the inline method defined by `def`, expanded; what is
    /// outside the subset in another source reported at the call. Types are compared in `owner`,
    /// which sees the opaque types of the objects around it through their paths, and all others through
    /// the `this` of their owner.
    pub fn inline_call(
        &mut self,
        call: TNodeId,
        def: TNodeId,
        owner: SymbolId,
    ) -> Result<TNodeId, Unsupported> {
        let outer = self.u.set_opaque_view(OpaqueView::of_expansion(owner));
        let expanded = self.expand_lifted(call, def, owner);
        self.u.set_opaque_view(outer);
        expanded
    }

    /// Expands `call` as `inline_call` does, in the comparison owner set.
    fn expand_lifted(
        &mut self,
        call: TNodeId,
        def: TNodeId,
        owner: SymbolId,
    ) -> Result<TNodeId, Unsupported> {
        let span = self.tpd.span(call);
        self.u.profile.counters.inline_expansions += 1;
        let mut lifted = Vec::new();
        self.lift_bindings(call, &mut lifted, None);
        let made_from = self.tpd.len();
        let expanded = self.recorded_expansion(call, def, |i| i.expand_call(call, def, owner));
        let expanded = expanded.map_err(|e| self.at_call(e, span))?;
        if self.depth == 0 {
            self.check_expanded_classes(expanded, made_from);
        }
        if lifted.is_empty() {
            return Ok(expanded);
        }
        let (stats, tpe) = (self.tpd.list(&lifted), self.tpd.get(expanded).tpe);
        Ok(self.tpd.node(T::Block { stats, expr: expanded }, span, tpe, None))
    }

    /// Refusal at `at` of a call at `span`: at the call if `at` is in another source, the
    /// reason of a macro expansion refused at `at` moved along.
    fn at_call(&mut self, Unsupported { at, refusal }: Unsupported, span: Span) -> Unsupported {
        if !at.is_in_other_source() {
            return Unsupported { at, refusal };
        }
        self.macro_refusals.iter_mut().filter(|r| r.0 == at).for_each(|r| r.0 = span);
        Unsupported { at: span, refusal }
    }

    /// Moves the statements of the blocks and the bindings of the inlined trees in the function
    /// part of `t` to `lifted`, each placed at `at` if given (dotty's `liftBindings`).
    fn lift_bindings(&mut self, t: TNodeId, lifted: &mut Vec<TNodeId>, at: Option<Span>) -> TNodeId {
        match self.tpd.tree(t).clone() {
            T::Block { stats, expr } => {
                for s in self.tpd.items(stats).to_vec() {
                    lifted.push(self.lifted_at(s, at));
                }
                self.lift_bindings(expr, lifted, at)
            }
            T::Inlined { call, bindings, expansion } => {
                for b in self.tpd.items(bindings).to_vec() {
                    lifted.push(self.lifted_at(b, at));
                }
                let inner = call.map(|c| self.tpd.span(c)).filter(|s| s.exists());
                let expansion = self.lift_bindings(expansion, lifted, inner);
                let bindings = self.tpd.list(&[]);
                self.tpd.get_mut(t).tree = T::Inlined { call, bindings, expansion };
                t
            }
            T::Apply { fun, .. } | T::TypeApply { fun, .. } => {
                let lifted_fun = self.lift_bindings(fun, lifted, at);
                if let T::Apply { fun, .. } | T::TypeApply { fun, .. } = &mut self.tpd.get_mut(t).tree {
                    *fun = lifted_fun;
                }
                t
            }
            T::Select { qualifier, name } => {
                let qualifier = self.lift_bindings(qualifier, lifted, at);
                self.tpd.get_mut(t).tree = T::Select { qualifier, name };
                t
            }
            _ => t,
        }
    }

    /// `t` and its subtrees placed at `at`, without the arguments inlined from outside (dotty's
    /// `liftFromInlined`).
    fn lifted_at(&mut self, t: TNodeId, at: Option<Span>) -> TNodeId {
        let Some(at) = at else { return t };
        if let T::Inlined { call: None, bindings, expansion } = *self.tpd.tree(t)
            && bindings.is_empty()
        {
            return expansion;
        }
        let node = self.tpd.get(t);
        let (tree, tpe, sym) = (node.tree.clone(), node.tpe, node.sym);
        let copy = self.tpd.node(tree, at, tpe, sym);
        self.host.copied_call(t, copy);
        crate::tpd::map_traversed(self, copy, &mut |i, c| i.lifted_at(c, Some(at)));
        copy
    }

    fn expand_call(&mut self, call: TNodeId, def: TNodeId, owner: SymbolId) -> Result<TNodeId, Unsupported> {
        let span = self.tpd.span(call);
        if self.depth >= self.host.max_inlines() {
            return Err((span, "maximal number of successive inlines exceeded").into());
        }
        if self.depth == 0 {
            self.outermost_span = self.typer_calls.first().map_or(span, |&(s, _)| s);
            self.after_typer = false;
            self.enter_outermost_call(call);
        }
        let op = self.compiletime_op(call);
        if let Some(reduced) = self.intrinsic(op.as_deref(), call, owner)? {
            return Ok(reduced);
        }
        let transparent = self.tpd.sym(def).is_some_and(|m| self.u.symbol(m).flags.has(TRANSPARENT));
        let (outer_after_typer, outer_transparent) = (self.after_typer, self.in_transparent);
        self.after_typer |= !self.transparent_only && !transparent;
        self.in_transparent |= transparent;
        self.depth += 1;
        let mut owners = std::iter::successors(Some(owner), |&x| self.u.symbol(x).owner);
        self.enclosing_class = owners.find(|&x| self.u.symbol(x).kind == Kind::Class);
        if !self.transparent_only {
            self.type_this_qualifiers(call);
        }
        self.calls.push(span);
        let outer_implicits = self.local_implicits;
        self.local_implicits |= self.defines_implicit(def);
        let outer_macro = std::mem::replace(&mut self.in_macro_result, false);
        let expanding = self.enter_library_body(def);
        let outer_errors = self.enter_expansion_errors();
        let expanded = self.within_call(Some(call), |i| expand::Expansion::new(i, call, owner).inlined(def));
        let failed = self.leave_expansion_errors(outer_errors, span);
        self.expanding.truncate(expanding);
        self.calls.pop();
        (self.local_implicits, self.in_macro_result, self.after_typer) =
            (outer_implicits, outer_macro, outer_after_typer);
        self.in_transparent = outer_transparent;
        self.depth -= 1;
        let expand::Expanded { bindings, expansion, this_proxied } = expanded?;
        if op.as_deref() == Some(names::nme::ERROR_METHOD) {
            self.issue_error(call)?;
        }
        self.finish(expansion, failed)?;
        let locals: Vec<SymbolId> = bindings.iter().filter_map(|&b| self.tpd.sym(b)).collect();
        let tpe = self.tpd.tpe(expansion);
        let declared = Some(self.tpd.tpe(call))
            .filter(|&t| !transparent && !locals.iter().any(|&s| self.mentions(t, s)));
        let tpe = self
            .avoid(tpe, &locals)
            .or(declared)
            .ok_or((span, "inline expansion of a type referring to a binding"))?;
        let tpe = super::prefix_seen::class_params_seen(self.u, tpe);
        let expanded = if this_proxied { self.tpd.tpe(expansion) } else { tpe };
        let expansion = self.sealed(&locals, expansion, tpe)?;
        let inlined = self.inlined_node(call, &bindings, expansion, tpe);
        self.sealed_opaques(inlined, call, &locals, expanded)
    }

    /// Makes the `Inlined` tree of `call`, marked `InlinedAfterTyper` for an outermost call the
    /// inliner expands after typing.
    fn inlined_node(
        &mut self,
        call: TNodeId,
        bindings: &[TNodeId],
        expansion: TNodeId,
        tpe: TypeId,
    ) -> TNodeId {
        let bindings = self.tpd.list(bindings);
        let span = self.tpd.span(call);
        let tree = T::Inlined { call: Some(call), bindings, expansion };
        let inlined = self.tpd.node(tree, span, Some(tpe), None);
        if self.depth == 0 && !self.transparent_only {
            self.tpd.mark(inlined, Mark::InlinedAfterTyper);
        }
        inlined
    }

    /// Refuses `expansion` if an inline call is left in it, unless it `failed` with an error, else
    /// heals its quotes if it is the expansion of the outermost call (`heal_quotes`).
    fn finish(&mut self, expansion: TNodeId, failed: bool) -> Result<(), Unsupported> {
        if let Some(inner) = self.inline_ref_in(expansion, 0).filter(|_| !failed) {
            return Err((self.tpd.span(inner), "inline call in an inline expansion").into());
        }
        if self.depth == 0 {
            self.heal_quotes(expansion);
        }
        Ok(())
    }

    /// A reference to an inline method in `t` at staging level `level` of the expansion, outside
    /// the arguments inlined from outside, quotes and erroneous trees (an unreduced inline match).
    pub fn inline_ref_in(&self, t: TNodeId, level: i32) -> Option<TNodeId> {
        let level = level + self.staging_level(t);
        match *self.tpd.tree(t) {
            _ if self.tpd.get(t).tpe.is_some_and(|e| *self.u.ty(e) == Type::Error) => return None,
            T::Inlined { call: None, .. } => return None,
            T::Inlined { bindings, expansion, .. } => {
                let parts = [self.tpd.items(bindings), &[expansion]].concat();
                return parts.into_iter().find_map(|c| self.inline_ref_in(c, level));
            }
            T::Ident { .. } | T::Select { .. } if level == 0 => {
                let inline = self.tpd.sym(t).is_some_and(|s| {
                    let s = self.u.symbol(s);
                    s.kind == Kind::Def
                        && s.flags.has(INLINE)
                        && (!self.transparent_only || s.flags.has(TRANSPARENT))
                });
                if inline {
                    return Some(t);
                }
            }
            _ => {}
        }
        self.tpd.children(t).into_iter().find_map(|c| self.inline_ref_in(c, level))
    }

    /// Gives the qualifier of each `this` in `t` its class's symbol and type, as dotty's copy of
    /// the call in `inlineCall` does after the typer.
    pub fn type_this_qualifiers(&mut self, t: TNodeId) {
        if self.transparent_only {
            return;
        }
        if let T::This { qual } = *self.tpd.tree(t)
            && let Some(c) = self.tpd.sym(t)
            && self.tpd.get(qual).tpe.is_none()
        {
            let tpe = crate::defn::type_ref(self.u, c);
            let node = self.tpd.get_mut(qual);
            (node.sym, node.tpe) = (Some(c), Some(tpe));
        }
        for c in self.tpd.traversed(t) {
            self.type_this_qualifiers(c);
        }
    }
}
