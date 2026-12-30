// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Desugar.scala
//   compiler/src/dotty/tools/dotc/ast/TreeInfo.scala
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Context functions: a term expected to be one wrapped in a context closure (dotty's
//! `makeContextualFunction`).

use super::{Pt, Refusal, Typer};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::flags as f;
use syntax::ast::modifiers::Modifiers;
use syntax::ast::{NodeId, TName, Tree};
use tasty::{TypeId, TypeVars};

/// How many nested context function results or variable bounds are followed.
pub const MAX_NESTING: u32 = 32;

impl Typer<'_> {
    /// Whether parameter `p` is a `given` one.
    pub fn is_given_param(&self, p: NodeId) -> bool {
        matches!(*self.ast.tree(p), Tree::ValDef { mods, .. } if self.ast.modifiers(mods).flags.is(f::GIVEN))
    }

    /// `id` typed against context function type `pt` as `(contextual$1: A, …) ?=> id` (dotty's
    /// `makeContextualFunction`, the check of `typedUnadapted` with `isApplyProto`), the annotations of
    /// parameter types at the parameters of the function type as written, without positions for
    /// one from elsewhere; `None` where dotty types `id` as it is, as in the
    /// inlining phase.
    pub fn contextual_function(&mut self, id: NodeId, pt: Pt, ctx: Ctx) -> Option<TNodeId> {
        let Pt::Type(p) = pt else { return None };
        if ctx.after_typer
            || ctx.mode.is(Mode::PATTERN)
            || self.shared_trees.ahead.get(&id).is_some_and(|e| e.iter().any(|&(o, _)| o == ctx.owner))
            || !self.is_term_tree(id)
            || self.is_contextual_closure(id)
        {
            return None;
        }
        self.wrapped_contextual(id, p, ctx)
    }

    /// Types `(contextual$1: A, …) ?=> id` against `pt`; `None` if that is no context function type.
    pub fn wrapped_contextual(&mut self, id: NodeId, pt: TypeId, ctx: Ctx) -> Option<TNodeId> {
        let (ifpt, formals) = match self.expected_context_function(pt) {
            Ok(found) => found?,
            Err(what) => return Some(self.unsupported(id, what)),
        };
        let wildcard = formals.iter().any(|&t| self.has_proto_wildcard(t));
        let span = self.ast.span(id);
        let at = span.start_pos();
        let applied = self.dependent_context_function(ifpt).or_else(|| self.erased_context_names(ifpt));
        let mut names = applied.into_iter().flat_map(|(ps, _)| ps).map(|(n, _)| n);
        let erased = self.erased_context_function(ifpt).map(|(_, _, e)| e).unwrap_or_default();
        let mut params = Vec::new();
        for (i, formal) in formals.into_iter().enumerate() {
            let tpt = self.ast.node(Tree::TypeTree);
            self.ast.with_span(tpt, at);
            if !wildcard {
                let formal = self.u.bounds(formal).map_or(formal, |(lo, _)| lo);
                let typed = self.type_tree(formal, at, true);
                let written = self.written_param_pos(ifpt, i);
                self.tpd.set_annotation_span(typed, written.unwrap_or(syntax::ast::Span::NONE));
                self.splices.insert(tpt, typed);
            }
            let named = names.next().map(|n| self.u.name(n).to_owned());
            let name = match &named {
                Some(n) => self.name(n),
                None => self.fresh_name(span, "", names::name_kinds::CONTEXT_FUNCTION_PARAM),
            };
            let name = TName { name, is_type: false };
            let flags = if erased.get(i) == Some(&true) { f::GIVEN.or(f::ERASED) } else { f::GIVEN };
            let mods = self.ast.mods(Modifiers::with_flags(flags));
            let param = self.ast.node(Tree::ValDef { name, tpt, rhs: None, mods });
            if let Some(n) = named {
                let num = self.context_param_number(span, &n);
                self.hidden_params.insert(param, num);
            }
            self.ast.with_span(param, at);
            params.push(param);
        }
        let args = self.ast.list(&params);
        let function = self.ast.node(Tree::Function { args, body: id, mods: None, wildcard: false });
        self.ast.with_span(function, span.to_synthetic());
        Some(self.typed_function(function, args, id, Pt::Type(ifpt), ctx))
    }

    /// The parameter types of contextual closure `(using x1, …, xN) => f` from `f`, an identifier
    /// of a single term of a context function type of N parameters, and `f` typed and spliced;
    /// `None` for another closure, `f` then left untyped (dotty's `calleeType` of a contextual
    /// closure).
    pub fn contextual_callee_types(
        &mut self,
        params: &[NodeId],
        body: NodeId,
        ctx: Ctx,
    ) -> Option<(Vec<TypeId>, NodeId)> {
        let contextual = params.first().is_some_and(|&p| self.is_given_param(p));
        let Tree::Ident { name } = *self.ast.tree(body) else { return None };
        if !contextual || name.is_type {
            return None;
        }
        let text = self.text(name.name).to_owned();
        let found = self.find_ref(&text, false, ctx).ok()??;
        let [s] = found.syms[..] else { return None };
        self.complete(s);
        let info = match found.prefix {
            Some(prefix) => self.u.member_info(prefix, s),
            None => self.u.info(s),
        };
        let info = self.u.by_name(info).unwrap_or(info);
        self.context_function_parts(info).filter(|(f, _)| f.len() == params.len())?;

        let typed = self.typed_unadapted(body, Pt::Any, ctx);
        let tpe = self.zonk(self.tpd.tpe(typed));
        let tpe = self.u.widen(tpe);
        let (formals, _) = self.context_function_parts(tpe).filter(|(f, _)| f.len() == params.len())?;
        Some((formals, self.spliced(typed)))
    }

    /// Whether `t` is a context function type (dotty's `isContextFunctionType`).
    pub fn is_context_function_type(&mut self, t: TypeId) -> bool {
        !matches!(self.as_context_function(t), Ok(None))
    }

    /// `t`, or the upper bound of the uninstantiated type variable it is, transitively (dotty's
    /// `underlyingApplied`, and `decomposeProtoFunction` for a `TypeParamRef`).
    pub fn var_upper(&mut self, t: TypeId) -> TypeId {
        let mut t = self.zonk(t);
        for _ in 0..MAX_NESTING {
            let Some(v) = self.u.var(t) else { break };
            t = self.constraint.bounds(v).1;
            t = self.zonk(t);
        }
        t
    }

    /// The context function type expected type `t` is, its alias completed, as `L.C` of
    /// `(summon[Int]: L.C)` before `object L` (dotty's `typedUnadapted` for each term).
    fn expected_context_function(&mut self, t: TypeId) -> Result<Option<(TypeId, Vec<TypeId>)>, Refusal> {
        self.completing_types(|typer| typer.as_context_function(t))
    }

    /// The context function type `t` is, a type variable's upper bound, dealiased, with its
    /// parameter types (dotty's `asContextFunctionType`); `Err` for one the subset leaves out.
    pub fn as_context_function(&mut self, t: TypeId) -> Result<Option<(TypeId, Vec<TypeId>)>, Refusal> {
        let t = self.var_upper(t);
        let d = self.u.dealias(t);
        if let Some((params, _)) = self.context_function_parts(d) {
            return Ok(Some((d, params)));
        }
        if let Some((params, _, _)) = self.erased_context_function(d) {
            return Ok(Some((d, params)));
        }
        match self.dependent_context_function(d) {
            Some((params, result)) if self.context_function_parts(result).is_none() => {
                Ok(Some((d, params.into_iter().map(|(_, p)| p).collect())))
            }
            Some(_) => Err(Refusal::gap("curried dependent context function type")),
            None => Ok(None),
        }
    }

    /// Whether `id` is a term, or stands for a typed one.
    fn is_term_tree(&self, id: NodeId) -> bool {
        match self.ast.tree(id) {
            Tree::TypedSplice { sym } => !sym.is_type,
            Tree::TypeTree => self.splices.get(&id).is_some_and(|&t| {
                !matches!(
                    self.tpd.tree(t),
                    T::TypeTree { .. }
                        | T::AppliedTypeTree { .. }
                        | T::SingletonTypeTree { .. }
                        | T::ByNameTypeTree { .. }
                        | T::TypeBoundsTree { .. }
                        | T::LambdaTypeTree { .. }
                        | T::RefinedTypeTree { .. }
                )
            }),
            _ => self.ast.is_term(id),
        }
    }

    /// Whether `id` is a context function value, possibly in a block or standing for a typed
    /// closure of a context function type (dotty's `isContextualClosure`).
    fn is_contextual_closure(&mut self, id: NodeId) -> bool {
        match *self.ast.tree(id) {
            Tree::TypeTree => {
                let Some(&t) = self.splices.get(&id) else { return false };
                let tpe = self.tpd.tpe(t);
                self.is_closure_tree(t) && self.context_function_parts(tpe).is_some()
            }
            Tree::Function { args, .. } => {
                self.ast.items(args).first().is_some_and(|&p| self.is_given_param(p))
            }
            Tree::Block { stats, expr: Some(e) } if self.ast.items(stats).is_empty() => {
                self.is_contextual_closure(e)
            }
            _ => false,
        }
    }
}
