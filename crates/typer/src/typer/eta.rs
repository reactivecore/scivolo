// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/EtaExpansion.scala
//   compiler/src/dotty/tools/dotc/typer/Migrations.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Method references as function values (dotty's `etaExpand`): `m` as `(x1, ..., xn) => m(x1,
//! ..., xn)`, its impure prefix and arguments lifted into values before the function, its
//! parameter types from the method unless a function type of that arity is expected.

use super::refusal_errors::UNDERSCORE_AFTER_VALUE;
use super::{Pt, Refusal, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::{name_kinds, nme};
use syntax::ast::flags as f;
use syntax::ast::modifiers::Modifiers;
use syntax::ast::{NodeId, Span, TName, Tree};
use syntax::config::Migration;
use tasty::{MAX_IMPLEMENTED_ARITY, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// The arity of the function method reference `tree` is eta-expanded to against `pt`, `None`
    /// if it is not, as against a singleton type (dotty's `needsEta` and `arity` in `adaptNoArgs`).
    pub fn eta_arity(&mut self, tree: TNodeId, pt: Pt) -> Option<usize> {
        let tpe = self.tpd.tpe(tree);
        let info = self.method_info(tpe).unwrap_or(tpe);
        let singleton = matches!(pt, Pt::Type(p) if self.u.is_singleton(p));
        let params = self.u.method(info).filter(|_| !singleton)?.param_types();
        if let Pt::Type(p) = pt
            && let Some(n) = self.function_arity_below(p)
        {
            let defined = self.is_fully_defined(p) && !self.types().has_wildcard(p);
            return Some(if !defined && self.is_fully_defined(info) { 0 } else { n });
        }
        let n = params.len();
        let varargs = params.last().is_some_and(|&p| self.repeated_elem(p).is_some());
        (n > 1 || n == 1 && !varargs || matches!(pt, Pt::AnyFunction)).then_some(n)
    }

    /// N if `t` is a `FunctionN` type.
    fn function_arity(&mut self, t: TypeId) -> Option<usize> {
        (0..=MAX_IMPLEMENTED_ARITY).find(|&n| self.function_parts(t, n).is_some())
    }

    /// N if `t`, or the upper bound of the type variable it is, is a `FunctionN` type.
    pub fn function_arity_below(&mut self, t: TypeId) -> Option<usize> {
        let t = self.var_upper(t);
        self.function_arity(t)
    }

    /// Whether `tree` refers to a constructor.
    pub fn is_constructor_ref(&mut self, tree: TNodeId) -> bool {
        self.tpd.sym(self.tpd.meth_part(tree)).is_some_and(|s| self.u.symbol(s).name == nme::CONSTRUCTOR)
    }

    /// Whether `tree` refers to an inline implicit method, which is not eta-expanded.
    pub fn is_inline_implicit_ref(&mut self, tree: TNodeId) -> bool {
        self.tpd.sym(self.tpd.meth_part(tree)).is_some_and(|s| {
            let flags = &self.u.symbol(s).flags;
            flags.has(tasty::tags::INLINE) && flags.has(tasty::tags::IMPLICIT)
        })
    }

    /// Method reference `tree` eta-expanded against `pt` to a function of arity `xarity`.
    pub fn eta_expansion(
        &mut self,
        tree: TNodeId,
        pt: Pt,
        xarity: usize,
        ctx: Ctx,
    ) -> Result<TNodeId, Refusal> {
        let tpe = self.tpd.tpe(tree);
        let info = self.method_info(tpe).unwrap_or(tpe);
        let Type::Method { params, result, contextual: false, .. } = *self.u.ty(info) else {
            return Err(Refusal::gap("method value"));
        };
        let params = self.u.params_of(params).to_vec();
        let repeated = params.last().is_some_and(|&(_, p)| self.repeated_elem(p).is_some());
        let last = self.u.method(result).is_none_or(|m| m.implicit);
        let below = if let Pt::Type(p) = pt { Some(self.var_upper(p)) } else { None };
        let (function, unannotated) = match (pt, below) {
            (_, Some(p))
                if self.function_parts(p, params.len()).is_some()
                    || self.dependent_function_parts(p, params.len(), false).is_some()
                    || self.erased_function_parts(p, params.len(), false).is_some() =>
            {
                (true, None)
            }
            (Pt::Type(p), _) => self.sam_method_value(p)?,
            _ => (false, None),
        };
        let inferred = last && params.len() == xarity && function;
        let mut defs = Vec::new();
        let lifted = self.lift_app(&mut defs, tree, false, ctx)?;
        let lifted_tpe = self.tpd.tpe(lifted);
        let lifted_info = self.method_info(lifted_tpe).unwrap_or(lifted_tpe);
        let params = match self.u.method(lifted_info) {
            Some(m) if m.params.len() == params.len() => m.params.to_vec(),
            _ => params,
        };
        let java = self.tpd.sym(tree).is_some_and(|s| self.is_java_member(s));
        let span = self.proxy_applies.get(&tree).map_or_else(|| self.tpd.span(tree), |p| p.span);
        let whole = Span::synthetic(span.start(), span.end());
        let start = Span::synthetic(span.start(), span.start());
        let mut param_nodes = Vec::new();
        let mut ids = Vec::new();
        for (i, (name, p)) in params.iter().enumerate() {
            let tpt = self.ast.node(Tree::TypeTree);
            self.ast.with_span(tpt, start);
            if !inferred {
                let formal = if last && params.len() == xarity { self.fully_defined(*p)? } else { *p };
                let typed = self.type_tree(formal, start, false);
                self.splices.insert(tpt, typed);
            }
            let name = if java { name_kinds::synthetic_param(i) } else { self.u.name(*name).to_owned() };
            let name = self.name(&name);
            let name = TName { name, is_type: false };
            let erased = if self.u.is_erased_param(*p) { f::ERASED } else { f::EMPTY };
            let mods = self.ast.mods(Modifiers::with_flags(f::SYNTHETIC_TERM_PARAM.or(erased)));
            let param = self.ast.node(Tree::ValDef { name, tpt, rhs: None, mods });
            self.ast.with_span(param, start);
            param_nodes.push(param);
            let id = self.ast.node(Tree::Ident { name });
            self.ast.with_span(id, start);
            ids.push(id);
        }
        if repeated && let Some(last) = ids.last_mut() {
            *last = self.spread(*last, start);
        }
        let expected = below.filter(|_| inferred).and_then(|p| self.function_parts(p, ids.len()));
        let fun = self.eta_body_fun(lifted, expected.map(|(types, _)| types), ctx);
        let args = self.ast.list(&ids);
        let body = self.ast.node(Tree::Apply { fun, args });
        self.ast.with_span(body, whole);
        let params = self.ast.list(&param_nodes);
        let function = self.ast.node(Tree::Function { args: params, body, mods: None, wildcard: false });
        self.ast.with_span(function, whole);
        let mut closure = self.typed_function(function, params, body, pt, ctx);
        if let Some(parent) = unannotated {
            self.warn_not_functional_interface(tree, parent);
        }
        if !defs.is_empty() {
            let locals: Vec<SymbolId> = defs.iter().filter_map(|&d| self.tpd.sym(d)).collect();
            if !self.lifted_only_in_older_vars(closure, &locals) {
                closure = self
                    .no_local_refs(closure, &locals, &[], pt)
                    .ok_or(Refusal::gap("method value of a type referring to a lifted prefix"))?;
            }
            let block_span = defs.iter().fold(whole, |s, &d| s.union(self.tpd.span(d)));
            let stats = self.tpd.list(&defs);
            closure = self.build().block(stats, closure, block_span.to_synthetic());
        }
        Ok(self.adapt(closure, pt, ctx))
    }

    /// Builds `expr*` at `span`, passing `expr` to a repeated parameter.
    pub fn spread(&mut self, expr: NodeId, span: Span) -> NodeId {
        let star = self.name(nme::WILDCARD_STAR);
        let tpt = self.ast.node(Tree::Ident { name: TName { name: star, is_type: true } });
        self.ast.with_span(tpt, span);
        let typed = self.ast.node(Tree::Typed { expr, tpt });
        self.ast.with_span(typed, span);
        typed
    }

    /// `qual _` (dotty's `typedAsFunction`): `qual` eta-expanded, or a function value already.
    pub fn typed_as_function(&mut self, id: NodeId, qual: NodeId, pt: Pt, ctx: Ctx) -> TNodeId {
        let pt1 = match pt {
            Pt::Type(p) if self.function_arity(p).is_some() => pt,
            _ => Pt::AnyFunction,
        };
        let res = self.typed(qual, pt1, ctx);
        if self.is_error(res) {
            return res;
        }
        let mut end = res;
        while let T::Block { expr, .. } = *self.tpd.tree(end) {
            end = expr;
        }
        if !matches!(self.tpd.tree(end), T::Closure { .. }) {
            let tpe = self.tpd.tpe(res);
            let widened = self.u.widen(tpe);
            if self.function_arity(widened).is_none() {
                let what = Refusal::error("`_` after a value that is not a function");
                return self.unsupported(id, what.reported_as(UNDERSCORE_AFTER_VALUE));
            }
        }
        let span = self.ast.span(id);
        let msg = "The trailing ` _` for eta-expansion is unnecessary;\nthe compiler performs eta-expansion \
            automatically, so you can write the function value directly instead."
            .to_owned()
            + &self.rewrite_notice("This construct", "3.4-migration");
        self.error_or_migration_warning(span, msg, Migration::FunctionUnderscore);
        res
    }

    /// Whether `tree` is a closure of a method whose body spans it, as eta-expansion makes, after
    /// lifted values or not.
    pub fn is_eta_closure(&mut self, tree: TNodeId) -> bool {
        let T::Block { stats, expr } = *self.tpd.tree(tree) else { return false };
        if matches!(self.tpd.tree(expr), T::Block { .. }) {
            return self.is_eta_closure(expr);
        }
        let (&[def], T::Closure { .. }) = (self.tpd.items(stats), self.tpd.tree(expr)) else { return false };
        let T::DefDef { rhs: Some(rhs), .. } = *self.tpd.tree(def) else { return false };
        self.tpd.span(def).to_synthetic() == self.tpd.span(rhs)
    }
}
