// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Constants.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Fitting a typed tree to what its context expects (dotty's `adapt`), as far as the subset
//! goes: a tree that fits as it is, a numeric constant converted, a value discarded for `Unit`.

use super::implicits::{Goal, OTHER_TYPE};
use super::literals::lossy_widening;
use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{Mark, TNodeId, Tree as T};
use syntax::ast::constant::Constant;
use syntax::ast::{Span, TName, Tree};
use tasty::{Type, TypeId};

impl Typer<'_> {
    /// `tree` fitted to `pt`: unchanged if it conforms; a tree that needs more of dotty's `adapt`
    /// than the subset has is outside it.
    pub fn adapt(&mut self, tree: TNodeId, pt: Pt, ctx: Ctx) -> TNodeId {
        let apply_selected = ctx.mode.is(Mode::APPLY_QUALIFIER);
        let ctx = ctx.with_mode(ctx.mode.without(Mode::APPLY_QUALIFIER));
        let (redundant_apply, readapt_ctx) = (ctx.mode.is(Mode::REDUNDANT_APPLY), ctx);
        let ctx = ctx.with_mode(ctx.mode.without(Mode::REDUNDANT_APPLY));
        let Some(tpe) = self.tpd.get(tree).tpe else { return tree };
        if apply_selected && self.is_proxy_apply(tree) {
            return tree;
        }
        if matches!(self.u.ty(tpe), Type::Error) || matches!(pt, Pt::Fun(_) | Pt::PolyFun(_)) {
            return tree;
        }
        let no_views = ctx.mode.is(Mode::NO_VIEWS);
        let candidate = ctx.mode.is(Mode::CANDIDATE);
        let span = self.tpd.span(tree);
        let keeps_pending = ctx.mode.is(Mode::PENDING_CLASSES);
        let type_member = self.u.sym_of(tpe).is_some_and(|s| {
            self.u.is_type_symbol(s)
                && (!self.u.is_class(s) || keeps_pending && self.is_pending_plain_class(s))
        });
        let info = if type_member { None } else { self.method_info(tpe) };
        let method = info.or(Some(tpe)).map(|i| *self.u.ty(i));
        if let Some(Type::Poly { .. }) = method {
            return match self.with_type_vars(tree) {
                Ok(applied) => self.adapt(applied, pt, readapt_ctx),
                Err(what) => {
                    self.unsupported_at(span, what);
                    tree
                }
            };
        }
        if let Some(Type::Method { implicit: true, .. }) = &method {
            if ctx.mode.is(Mode::ASSIGNMENT_LHS) {
                return tree;
            }
            if self.is_proxy_apply(tree) {
                return self.proxy_apply_not_value(tree);
            }
            let info = self.method_info(tpe).unwrap_or(tpe);
            let meth = self.tpd.sym(self.tpd.meth_part(tree));
            let fits = self.constrain_applied_result(meth, info, pt);
            if matches!(fits, Ok(false))
                && let Some(closure) = self.expanded_contextual(tree, pt, ctx)
            {
                return closure;
            }
            if matches!(fits, Ok(false))
                && let Pt::Type(p) = pt
                && self.function_arity_below(p).is_some()
                && let Some(arity) = self.eta_arity(tree, pt)
                && let Ok(closure) = self.eta_expansion(tree, pt, arity, ctx)
            {
                return closure;
            }
            if candidate && matches!(fits, Ok(false)) {
                self.unsupported_at(span, OTHER_TYPE);
                return tree;
            }
            let applied = self
                .refinement_result(info, meth, pt)
                .and_then(|()| self.implicit_clause_applied(tree, Pt::Any, ctx));
            return match applied.inspect(|&apply| self.settle_adapted(apply, pt, ctx)) {
                Ok(apply) => self.adapt(apply, pt, readapt_ctx),
                Err(what) => {
                    self.unsupported_at(self.block_result_span(tree), what);
                    tree
                }
            };
        }
        if let Some(Type::Method { params, result, implicit: false, .. }) = &method {
            if let Some(arity) = self.eta_arity(tree, pt)
                && (!self.is_constructor_ref(tree) || self.is_proxy_method(tree))
                && !self.is_inline_implicit_ref(tree)
                && !ctx.mode.is(Mode::PATTERN)
            {
                if redundant_apply {
                    return tree;
                }
                return match self.eta_expansion(tree, pt, arity, ctx) {
                    Ok(closure) => closure,
                    Err(what) => {
                        self.unsupported_at(span, what);
                        tree
                    }
                };
            }
            if self.u.params_of(*params).is_empty()
                && !self.is_proxy_apply(tree)
                && (self.is_constructor_ref(tree) || self.is_auto_applicable(tree))
            {
                let apply = self.build().apply(tree, &[], *result, span.to_synthetic());
                self.fold_apply(apply);
                self.settle_adapted(apply, pt, ctx);
                return self.adapt(apply, pt, readapt_ctx);
            }
        }
        if matches!(method, Some(Type::Method { .. } | Type::Poly { .. })) {
            return self.missing_args(tree);
        }
        if !apply_selected && let Some(applied) = self.context_function_applied(tree, pt, ctx) {
            return applied.unwrap_or_else(|what| {
                self.unsupported_at(span, what);
                tree
            });
        }
        let expands_in_search = ctx.after_typer && ctx.mode.is(Mode::CANDIDATE);
        if !expands_in_search && let Some(inlined) = self.inlined_transparent(tree, pt, ctx) {
            self.settle_adapted(inlined, pt, ctx);
            return self.adapt(inlined, pt, ctx);
        }
        if let Some(call) = self.scala2_macro_call(tree) {
            return call;
        }
        self.record_inline_call(tree, ctx);
        let Pt::Type(pt) = pt else { return tree };
        if ctx.mode.is(Mode::PATTERN) {
            if let Err(what) = self.check_pattern_equality(tree, pt, ctx) {
                self.unsupported_at(span, what);
            }
            return tree;
        }
        self.complete_refined_members(tpe, pt);
        let lifts = self.u.opaque_lifts();
        if self.conforms(tpe, pt)
            || self.complete_reached_unit_classes(tpe, pt) && self.conforms(tpe, pt)
            || self.complete_named_type_members(tpe, pt) && self.conforms(tpe, pt)
            || self.completed_refined_members(tpe, pt) && self.conforms(tpe, pt)
            || self.completed_match_members(pt) && self.conforms(tpe, pt)
        {
            if let Some(ascribed) = self.opaque_ascribed(tree, pt, lifts) {
                return ascribed;
            }
            return self.gadt_adapted_simplified(tree, pt);
        }
        if self.types().is_inferred_from(pt, tpe) {
            return tree;
        }
        if let Some(converted) = self.converted_constant(tree, pt) {
            return self.adapt(converted, Pt::Type(pt), ctx);
        }
        if !no_views && let Some(widened) = self.numeric_view(tree, pt) {
            return widened;
        }
        match self.captured_cast(tree, pt, ctx) {
            Some(Ok(cast)) => return self.adapt(cast, Pt::Type(pt), ctx),
            Some(Err(what)) => self.unsupported_at(span, what),
            None => {}
        }
        let instantiated = self.zonk(pt);
        if crate::defn::referenced_class(self.u, instantiated)
            .is_some_and(|c| c == self.defn.unit || self.u.full_name(c) == crate::defn::UNIT)
        {
            self.check_unit_purity(tree);
            self.check_value_discard(tree);
            return self.discarded(tree, span);
        }
        if let Some(sam) = self.to_sam(tree, pt) {
            return sam;
        }
        if let Some(applied) = self.case_companion_applied(tree, pt, ctx) {
            return applied.unwrap_or_else(|what| {
                self.unsupported_at(span, what);
                tree
            });
        }
        if let Some(cast) = self.matchable_cast(tree, pt).or_else(|| self.java_null_stripped(tree)) {
            return self.adapt(cast, Pt::Type(pt), ctx);
        }
        if !no_views && let Some(values) = self.named_tuple_values(tree, pt, ctx) {
            return self.adapt(values, Pt::Type(pt), ctx);
        }
        let converted = if no_views { Ok(None) } else { self.converted(tree, Goal::Conform(pt), ctx) };
        match converted {
            Ok(Some(converted)) => converted,
            Ok(None) if candidate && !self.may_be_defined_further(tpe, pt) => {
                self.unsupported_at(span, OTHER_TYPE);
                tree
            }
            Ok(None) if self.defined_further(tpe, pt) => self.gadt_adapted_simplified(tree, pt),
            Ok(None) if self.defined_fail_bottom(tpe).is_some() => self.adapt(tree, Pt::Type(pt), ctx),
            Ok(None) if let Some(defined) = self.defined_fail_bottom(pt) => {
                self.adapt(tree, Pt::Type(defined), ctx)
            }
            Ok(None) if candidate => {
                self.unsupported_at(span, OTHER_TYPE);
                tree
            }
            Ok(None) => self.type_mismatch(tree, pt).unwrap_or_else(|| {
                let what = match self.mismatch_uncertain(tree, pt) {
                    _ if self.constraint.is_exhausted() => {
                        super::Refusal::gap(crate::constraint::CHECKS_TOO_DEEP)
                    }
                    true => super::report::UNCERTAIN_MISMATCH,
                    false => super::report::MISMATCH,
                };
                self.unsupported_at(span, what);
                tree
            }),
            Err(what) => {
                self.unsupported_at(span, what);
                tree
            }
        }
    }

    /// `tree.toTuple` if `tree` is a named tuple and `pt` derives from `Tuple`.
    fn named_tuple_values(&mut self, tree: TNodeId, pt: TypeId, ctx: Ctx) -> Option<TNodeId> {
        let tuple = self.resolve_full_name(crate::defn::TUPLE, true)?;
        if !self.is_named_tuple_type(self.tpd.tpe(tree)) || self.u.base_type(pt, tuple).is_none() {
            return None;
        }
        let name = TName { name: self.name(names::nme::TO_TUPLE), is_type: false };
        let qualifier = self.spliced(tree);
        let select = self.ast.node(Tree::Select { qualifier, name });
        self.ast.with_span(select, self.tpd.span(tree).to_synthetic());
        Some(self.typed(select, Pt::Any, ctx))
    }

    /// `{ tree; () }` (dotty's `Block(tree :: Nil, unitLiteral)`).
    pub fn discarded(&mut self, tree: TNodeId, span: Span) -> TNodeId {
        let literal = self.build().literal(Constant::Unit, span.end_pos());
        self.tpd.mark(literal, Mark::SyntheticUnit);
        let stats = self.tpd.list(&[tree]);
        self.build().block(stats, literal, span.to_synthetic())
    }

    /// The constant of the type of `tree` converted to `pt` (dotty's `adaptToSubType` with
    /// `convertTo` and `adaptConstant`); `(1: Byte)` has none.
    pub fn converted_constant(&mut self, tree: TNodeId, pt: TypeId) -> Option<TNodeId> {
        let tpe = self.tpd.get(tree).tpe?;
        let value = self.constant_of_type(tpe)?;
        let converted = self.convert_constant(&value, pt).filter(|c| c.tag() != value.tag())?;
        let lossy = match (&value, &converted) {
            (Constant::Int(i), Constant::Float(f)) => *f as i32 != *i,
            (Constant::Long(l), Constant::Float(f)) => *f as i64 != *l,
            (Constant::Long(l), Constant::Double(d)) => *d as i64 != *l,
            _ => false,
        };
        if lossy {
            let msg = lossy_widening(value.tag(), converted.tag());
            let span = self.tpd.span(tree);
            self.diags.warning_at(span.start(), span.end(), span.point(), msg);
        }
        Some(self.with_constant(tree, converted))
    }

    /// `tree` evaluated for constant `value`: the literal alone if `tree` is pure.
    fn with_constant(&mut self, tree: TNodeId, value: Constant) -> TNodeId {
        let span = self.tpd.span(tree);
        let tpe = self.build().literal_type(&value);
        if let T::Block { stats, expr } = *self.tpd.tree(tree) {
            let expr = self.with_constant(expr, value);
            return self.build().block(stats, expr, span);
        }
        let pure = matches!(self.tpd.tree(tree), T::Literal { .. }) || self.is_idempotent_expr(tree);
        let literal = self.tpd.node(T::Literal { value }, span, Some(tpe), None);
        if pure {
            if !matches!(self.tpd.tree(tree), T::Literal { .. }) {
                self.tpd.set_adapted(literal, tree);
            }
            return literal;
        }
        let stats = self.tpd.list(&[tree]);
        self.build().block(stats, literal, span.to_synthetic())
    }

    /// Determines the span of the result of `tree` inside its blocks, the tree dotty adapts.
    fn block_result_span(&self, mut tree: TNodeId) -> Span {
        while let T::Block { expr, .. } = *self.tpd.tree(tree) {
            tree = expr;
        }
        self.tpd.span(tree)
    }
}
