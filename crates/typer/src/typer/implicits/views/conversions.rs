// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Applying one conversion candidate to the tree of a view search (dotty's `typedImplicit` of a
//! view).

use super::super::super::{Pt, Refusal, Typer};
use super::super::candidates::{Candidate, macro_candidate_ref};
use super::super::failed_inlines::expanded_after_typer;
use super::super::function_goals::typed_as_implicit;
use super::super::misfits::{
    CONVERSION_OF_OTHER_TYPE as OF_OTHER, CONVERSION_TO_OTHER_TYPE as TO_OTHER, NOT_CONVERSION, SCALA2_MACRO,
};
use super::called_members::offered_members;
use super::member_fits::{lacks_member, refines_member};
use super::view_kinds::{ViewKind, view_kind};
use super::{Goal, ViewSearch};
use crate::ctx::{Ctx, Mode};
use crate::protected_access::javalib_only;
use crate::tpd::TNodeId;
use names::nme;
use tasty::tags::{PROTECTED, PROTECTEDqualified};
use tasty::{Binding, SymbolId, Type, TypeId};

/// The class of given conversions.
const CONVERSION: &str = "scala.Conversion";

impl ViewSearch<'_> {
    /// Applies conversion `c` to the tree with `c`'s implicit arguments if the result fits the
    /// goal, as `1` becomes `intToBig(1)`:
    ///
    /// - the result is constrained by the goal first (dotty's `constrainResult`), so `1` becomes
    ///   `of[Long](1L)` by `implicit def of[A: Num](a: A): Vec[A]` for a `Vec[Long]`;
    /// - a constant tree that does not fit the parameter type is converted to it, or to the numeric
    ///   bound of a type parameter (dotty's `adaptToSubType`);
    /// - the wildcards of the tree's type are captured where that fits, before trying it uncaptured,
    ///   never for a by-name parameter (dotty's `captureWildcardsCompat` before the view search in
    ///   `adapt`, which a by-name parameter fails by `checkNoWildcardCaptureForCBN`).
    ///
    /// A rejected candidate leaves no diagnostics, as a lossy widening of the constant.
    pub fn try_conversion(&self, t: &mut Typer<'_>, c: Candidate) -> Result<TNodeId, Refusal> {
        let reported = t.diags.items.len();
        let tried = self.applied_conversion(t, c);
        if tried.is_err() {
            t.diags.items.truncate(reported);
        }
        tried
    }

    fn applied_conversion(&self, t: &mut Typer<'_>, c: Candidate) -> Result<TNodeId, Refusal> {
        let (tree, goal, ctx) = (self.tree, self.goal, self.ctx);
        let kind = view_kind(t, c);
        if kind == ViewKind::None {
            return Err(NOT_CONVERSION);
        }
        t.history.count_try()?;
        let span = t.tpd.span(tree);
        let fun = macro_candidate_ref(t, c, span.start_pos(), ctx)?;
        let from = t.constraint.count();
        let mut fun = t.with_type_vars(fun)?;
        let fun_tpe = t.tpd.tpe(fun);
        let info = t.method_info(fun_tpe).unwrap_or(fun_tpe);
        if kind == ViewKind::Value {
            fun = t.viewing(c, goal, |t| self.conversion_apply(t, fun, from))?;
        } else if t.u.method(info).is_some_and(|m| m.implicit) {
            let at = span.start_pos();
            fun = t.viewing(c, goal, |t| t.with_implicit_args(fun, (at, at), ctx, 1))?;
        }
        let fun_tpe = t.tpd.tpe(fun);
        let info = t.method_info(fun_tpe).unwrap_or(fun_tpe);
        let Some(Binding { binder, params, result, implicit: false, .. }) = t.u.method(info) else {
            return Err(NOT_CONVERSION);
        };
        let [(name, param)] = params[..] else { return Err(NOT_CONVERSION) };
        let (param, by_name) = t.u.by_name(param).map_or((param, false), |p| (p, true));
        if let Goal::Conform(pt) = goal
            && t.u.method(result).is_none_or(|m| m.implicit)
        {
            let value = t.wildcard_result(result, Some(c.sym));
            let value = if t.is_context_function_type(pt) { value } else { t.context_result(value) };
            if t.speculatively(|t| t.conforms(value, pt)).0 {
                t.u.is_necessary_subtype_in(value, pt, &mut t.constraint);
            }
        }
        let arg_tpe = t.tpd.tpe(tree);
        if by_name && t.has_captured_arg(arg_tpe) {
            return Err(OF_OTHER);
        }
        let arg = if !by_name && let Some(c) = t.captured_wildcards(arg_tpe).filter(|&c| t.conforms(c, param))
        {
            t.cast_to_captured(tree, c)?
        } else if t.conforms(arg_tpe, param) {
            t.gadt_adapted(tree, param)
        } else if let Some(converted) = t.converted_constant(tree, param)
            && let tpe = t.tpd.tpe(converted)
            && t.conforms(tpe, param)
        {
            converted
        } else {
            return Err(OF_OTHER);
        };
        let method = t.tpd.sym(t.tpd.meth_part(fun));
        let result = t.applied_result(result, (binder, &[name]), method, &[t.tpd.tpe(arg)]);
        let converted = t.build().apply(fun, &[arg], result, span.to_synthetic());
        if lacks_member(t, result, goal) {
            return Err(TO_OTHER);
        }
        if let Some(params) = t.u.method(result).filter(|m| m.implicit).map(|m| m.params.to_vec()) {
            if let Goal::Conform(pt) = goal {
                let value = t.wildcard_result(result, Some(c.sym));
                let value = t.context_result(value);
                let (fits, _) = t.speculatively(|t| t.conforms(value, pt));
                if !fits {
                    return Err(TO_OTHER);
                }
                t.u.is_necessary_subtype_in(value, pt, &mut t.constraint);
            }
            let formals: Vec<TypeId> = params.iter().map(|&(_, p)| p).collect();
            let locked = std::mem::replace(&mut t.locked_vars, from);
            let instantiated = t.instantiate_param_vars(converted, &formals);
            t.locked_vars = locked;
            instantiated?;
        }
        let spans = (span.end_pos(), span.to_synthetic());
        let converted = t.viewing(c, goal, |t| t.with_implicit_args(converted, spans, ctx, 1))?;
        t.check_scala2_macro_candidate(c.sym, SCALA2_MACRO)?;
        let converted = t.viewing(c, goal, |t| self.adapted_to_goal(t, converted, from))?;
        let result = t.tpd.tpe(converted);
        if let Some(name) = goal.member()
            && !t.u.is_nothing_ref(result)
            && !offered_members(t, result, name)
                .into_iter()
                .any(|m| selectable_after_view(t, m, result, ctx) && !takes_params(t, m, goal))
            && !refines_member(t, result, name)
        {
            return Err(TO_OTHER);
        }
        if kind == ViewKind::Value {
            let pt = if let Goal::Conform(pt) = goal { Some(pt) } else { None };
            t.check_implicit_conversion_use(c.sym, converted, pt, ctx);
        }
        t.viewing(c, goal, |t| expanded_after_typer(t, converted, ctx))
    }

    /// Adapts the application `converted` of a conversion to the goal without converting it once
    /// more, its type variables of id `from` or later interpolated: a context function it gives is
    /// applied to its implicit arguments, unless the goal selects an `apply` without knowing its
    /// arguments, and wildcards of its type are captured (dotty's `typed(Apply(conv, arg), pt)` in
    /// `typedImplicit`).
    fn adapted_to_goal(
        &self,
        t: &mut Typer<'_>,
        converted: TNodeId,
        from: usize,
    ) -> Result<TNodeId, Refusal> {
        let mode = self.ctx.mode.with(Mode::NO_VIEWS).with(Mode::CANDIDATE);
        let (pt, mode) = match self.goal {
            Goal::Conform(pt) => (Pt::Type(pt), mode),
            Goal::Applied(..) => (Pt::Any, mode),
            goal if goal.member() == Some(nme::APPLY) => (Pt::Any, mode.with(Mode::APPLY_QUALIFIER)),
            _ => (Pt::Any, mode),
        };
        t.interpolate_zonked(converted, pt, from)?;
        typed_as_implicit(t, |t| t.adapt(converted, pt, self.ctx.with_mode(mode)))
    }

    /// Applies conversion value `fun` to its implicit arguments and selects its `apply`, its type
    /// first constrained to take the tree to the goal and the type variables of id `from` or later
    /// interpolated against `Conversion[A, pt]`, `A` the tree's type; not those of a generic one
    /// without a clause, `given c: [T] => Conversion[T, V]`, which the application to the tree
    /// instantiates (dotty's `typedImplicit` with `producesConversion`).
    fn conversion_apply(&self, t: &mut Typer<'_>, fun: TNodeId, from: usize) -> Result<TNodeId, Refusal> {
        let tpe = t.tpd.tpe(fun);
        let info = t.method_info(tpe).unwrap_or(tpe);
        let mut value = t.strip_implicit(info);
        let mut unclaused = false;
        if let Some(r) = t.u.by_name(value) {
            unclaused = value == info && t.constraint.count() > from;
            value = r;
        }
        let to = match self.goal {
            Goal::Conform(pt) => pt,
            _ => t.u.intern_type(Type::Wildcard(None)),
        };
        let function = t.function_class(1).ok_or(Refusal::gap("Function1"))?;
        let expected = t.u.intern_applied(function, &[t.tpd.tpe(self.tree), to]);
        if !t.conforms(value, expected) && !t.defined_further(value, expected) {
            return Err(OF_OTHER);
        }
        let at = t.tpd.span(self.tree).start_pos();
        let fun = t.with_implicit_args(fun, (at, at), self.ctx, 1)?;
        if !unclaused {
            let conversion = t.u.class_ref(CONVERSION);
            let adapted_to = t.u.intern_applied(conversion, &[t.tpd.tpe(self.tree), to]);
            t.interpolate(fun, Pt::Type(adapted_to), from)?;
            t.settle_type(fun, self.ctx);
        }
        let transparent =
            if self.ctx.after_typer { None } else { t.inlined_transparent(fun, Pt::Any, self.ctx) };
        let fun = transparent.unwrap_or(fun);
        t.record_inline_call(fun, self.ctx);
        let fun = expanded_after_typer(t, fun, self.ctx)?;
        let fun = match self.goal {
            Goal::Conform(pt) => self.gadt_cast_conversion(t, fun, value, pt),
            _ => fun,
        };
        t.with_apply(fun, Pt::Any, self.ctx)
    }

    /// Conversion value `fun` of type `value` cast to `Conversion[from, pt]` if it is one only by
    /// GADT bounds; a goal other than a type is a prototype, never a cast's target (dotty's
    /// `tryConversion` adapting a given `Conversion` to `pt`, and `insertGadtCast`).
    fn gadt_cast_conversion(&self, t: &mut Typer<'_>, fun: TNodeId, value: TypeId, pt: TypeId) -> TNodeId {
        let conversion = t.u.class_ref(CONVERSION);
        let derives = match (t.u.class_symbol(value), t.u.class_symbol(conversion)) {
            (Some(c), Some(conv)) => t.u.derives_from(c, conv),
            _ => false,
        };
        if !derives {
            return fun;
        }
        let target = t.u.intern_applied(conversion, &[t.tpd.tpe(self.tree), pt]);
        t.gadt_adapted(fun, target)
    }
}

/// Tells whether member `m` of a conversion's `result` lets the conversion serve its selection: not
/// private, and accessible or protected (dotty's `isAccessibleFrom` with `superAccess`), a
/// protected member that javalib adds to a JDK class only where it is accessible.
pub fn selectable_after_view(t: &mut Typer<'_>, m: SymbolId, result: TypeId, ctx: Ctx) -> bool {
    let s = t.u.symbol(m);
    if s.is_private() {
        return false;
    }
    let protected = s.flags.has(PROTECTED) || s.flags.has(PROTECTEDqualified);
    protected && !javalib_only(t.u, m) || t.is_accessible_from(m, Some(result), ctx)
}

/// Tells whether member `m` of a conversion's result takes parameters where `goal` selects another
/// member of it than `apply`, which would need an eta-expansion and a view (dotty's
/// `IgnoredProto.isMatchedBy`).
fn takes_params(t: &mut Typer<'_>, m: SymbolId, goal: Goal) -> bool {
    let Goal::Selected(_, (selected, _)) = goal else { return false };
    let info = t.u.info(m);
    let info = t.u.strip_poly(info);
    t.text(selected) != nme::APPLY && t.u.method(info).is_some_and(|m| !m.implicit && !m.params.is_empty())
}
