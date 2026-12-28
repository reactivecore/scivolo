// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Erasure.scala
//! The boxing of dotty's `Erasure`: each expression typed against the erasure of what is
//! expected there and adapted to it (`adapt.rs`).

mod calls;
mod class_literals;
pub(super) mod class_parents;
pub(super) mod erased_defs;
mod generic_arrays;
mod members;
mod receivers;

use super::adapt::{adapt, applied_to_none, ascription_type, erased_type, is_parameterless_ref};
use super::casts::type_of;
use super::erased_branches::{typed_branches, typed_switch, typed_try};
use super::eval_once::EvaluatedOnce;
use super::poly_functions::poly_function_member;
use super::type_tests::{intercept, is_test_or_cast};
use super::vc_elide::elided;
use crate::{Lower, Result, unsupported};
use receivers::receiver_type;
use tasty::{Erased, Kind, SymbolId, Type};
use typer::tpd::{Mark, TNodeId, Tree, try_map_children};

/// What the code `Erasure` types is evaluated in.
#[derive(Default)]
pub struct ErasureState {
    /// The method or constructor whose trees are typed, owning the values it defines; none
    /// outside `Erasure`.
    pub owner: Option<SymbolId>,
    /// The values `ev$N` not yet renumbered, those of earlier phases among them.
    pub evaluated_once: Vec<EvaluatedOnce>,
}

/// Types the methods of class definition `td` against their erased result types, and the
/// statements and field initializers of its body, after `ArrayConstructors`.
pub fn transform(l: &mut Lower, td: TNodeId) -> Result<()> {
    super::array_constructors::transform(l, td);
    let result = members::transform_class(l, td);
    l.erasure.owner = None;
    result
}

/// Qualifier `qualifier` of selection `sel` typed without an expected type, then adapted to the
/// class the selected member is called on; `sel`'s member retargeted by `inherited_by_class`,
/// `function_member` or `before_synthesized`.
fn typed_qualifier(l: &mut Lower, sel: TNodeId, qualifier: TNodeId) -> Result<TNodeId> {
    let retargeted = match l.tpd.sym(sel) {
        Some(m) => (calls::inherited_by_class(l, m))
            .or_else(|| calls::function_member(l, m))
            .or_else(|| super::synthetic::before_synthesized(l, m)),
        None => poly_function_member(l, sel, qualifier),
    };
    if let Some(m) = retargeted {
        l.tpd.get_mut(sel).sym = Some(m);
    }
    let owner = receiver_type(l, sel, qualifier)?;
    let qualifier = typed(l, qualifier, None)?;
    Ok(match owner {
        Some(owner) => {
            let adapted = adapt(l, qualifier, &owner);
            super::drop_inlined::adaptation_at_call(l, adapted, qualifier);
            adapted
        }
        None => qualifier,
    })
}

/// `t` with its subtrees typed against their erased expected types, then adapted to `pt`.
pub fn typed(l: &mut Lower, t: TNodeId, pt: Option<&Erased>) -> Result<TNodeId> {
    let boolean = Erased::Prim(&tasty::defn::PrimitiveClass::BOOLEAN);
    if is_test_or_cast(l, t) {
        intercept(l, t)?;
    }
    if generic_arrays::rewrite_select(l, t)? {
        return typed(l, t, pt);
    }
    let new = match *l.tpd.tree(t) {
        Tree::Apply { fun, args } => Some(calls::typed_apply(l, t, fun, args)?),
        Tree::Select { qualifier, name } => {
            Some(Tree::Select { qualifier: typed_qualifier(l, t, qualifier)?, name })
        }
        Tree::TypeApply { fun, .. } if !is_test_or_cast(l, t) => {
            return typed_type_apply(l, t, fun, pt);
        }
        Tree::TypeApply { fun, args } => {
            if let Tree::Select { qualifier, name } = *l.tpd.tree(fun) {
                let qualifier = typed_qualifier(l, fun, qualifier)?;
                l.tpd.get_mut(fun).tree = Tree::Select { qualifier, name };
                l.recopy_class_literals(fun);
            }
            Some(Tree::TypeApply { fun, args })
        }
        Tree::Block { stats, expr } => {
            let kept: Vec<_> = l
                .tpd
                .items(stats)
                .iter()
                .copied()
                .filter(|&s| match *l.tpd.tree(s) {
                    Tree::Import { .. } => false,
                    Tree::TypeDef { rhs, .. } => matches!(l.tpd.tree(rhs), Tree::Template { .. }),
                    _ => true,
                })
                .collect();
            l.tpd.get_mut(t).tree = Tree::Block { stats: l.tpd.list(&kept), expr };
            try_map_children(l, t, &mut |l, c| typed(l, c, if c == expr { pt } else { None }))?;
            l.recopy_class_literals(t);
            return Ok(t);
        }
        Tree::If { cond, thenp, elsep, inline } => {
            let cond = typed(l, cond, Some(&boolean))?;
            let branches = typed_branches(l, t, &[thenp, elsep], pt)?;
            Some(Tree::If { cond, thenp: branches[0], elsep: branches[1], inline })
        }
        Tree::WhileDo { cond, .. } => {
            let pt = |c| if c == cond { &boolean } else { &Erased::Unit };
            try_map_children(l, t, &mut |l, c| typed(l, c, Some(pt(c))))?;
            None
        }
        Tree::Return { expr, from } => {
            if is_unit_member(l, expr) && !l.tpd.span(t).is_synthetic() {
                return unsupported(l.tpd.span(t), "returns of Unit values of class members");
            }
            let result = l.tpd.sym(from).map(|m| match l.u.symbol(m).kind {
                Kind::Def => l.u.erased_method_value(m).1,
                _ => {
                    let info = l.u.info(m);
                    l.u.erase_value(info)
                }
            });
            typed_except(l, t, from, result.as_ref())?;
            None
        }
        Tree::Labeled { .. } => {
            let erased = l.u.erase_value(l.tpd.tpe(t));
            try_map_children(l, t, &mut |l, c| typed(l, c, Some(&erased)))?;
            None
        }
        Tree::Match { selector: Some(selector), cases, .. } => Some(typed_switch(l, selector, cases)?),
        Tree::Assign { lhs, .. } => {
            let erased = erased_type(l, lhs);
            typed_except(l, t, lhs, Some(&erased))?;
            if matches!(l.tpd.tree(lhs), Tree::Select { .. }) {
                try_map_children(l, lhs, &mut |l, c| typed(l, c, None))?;
            }
            super::captured_vars::drop_ascription(l, t);
            None
        }
        Tree::SeqLiteral { elemtpt, .. } => {
            let elem = match l.u.erase(l.tpd.tpe(t)) {
                Erased::Array(e) => *e,
                _ => {
                    let elem = l.u.erase(l.tpd.tpe(elemtpt));
                    let array = Erased::Array(Box::new(elem.clone()));
                    l.tpd.get_mut(t).tpe = Some(super::casts::type_of(l, &array));
                    elem
                }
            };
            typed_except(l, t, elemtpt, Some(&elem))?;
            None
        }
        Tree::Typed { expr, tpt } => {
            let ascribed = ascription_type(l, tpt);
            if ascribed == Erased::Unit {
                let expr = typed(l, expr, Some(&Erased::Unit))?;
                return Ok(pt.map_or(expr, |pt| adapt(l, expr, pt)));
            }
            typed_except(l, t, tpt, Some(&ascribed))?;
            if let (true, &Tree::Typed { expr, .. }) = (l.tpd.has_mark(tpt, Mark::UnboxedType), l.tpd.tree(t))
            {
                l.tpd.get_mut(t).span = l.tpd.span(expr);
            }
            None
        }
        Tree::ValDef { tpt, rhs: Some(rhs), .. } => {
            let sym = l.tpd.sym(t).expect("a value definition's symbol");
            let info = l.u.info(sym);
            let erased = l.u.erase_value(info).boxing_unit();
            let span = l.tpd.span(rhs);
            typed_except(l, t, tpt, Some(&erased))?;
            members::keep_class_literal_start(l, t, span);
            None
        }
        Tree::Try { expr, cases, finalizer } => Some(typed_try(l, t, (expr, cases, finalizer), pt)?),
        Tree::ClassLiteral { tpe } => {
            l.tpd.get_mut(t).span = syntax::ast::Span::NONE;
            Some(Tree::ClassLiteral { tpe: class_literals::erased_class_literal(l, tpe) })
        }
        _ => None,
    };
    if let Some(new) = new {
        l.tpd.get_mut(t).tree = new;
    }
    l.recopy_class_literals(t);
    let applied = is_parameterless_ref(l, t) || calls::is_unapplied_hash_code(l, t);
    if applied && calls::is_object_op(l, t) {
        let span = l.tpd.span(t);
        super::ident_prefix::qualify(l, t, span);
    }
    let t = if applied { applied_to_none(l, t) } else { t };
    retype_primitive_call(l, t);
    let (span, e) = (l.tpd.span(t), elided(l, t));
    let Some(pt) = pt else { return Ok(e) };
    let adapted = adapt(l, e, pt);
    if e != t && adapted != e {
        l.tpd.get_mut(adapted).span = super::adapt::from_start(span);
    }
    Ok(adapted)
}

/// Types `fun` of type application `t` as `typed` does, without the type arguments; a call of a
/// method whose last clause has type parameters only is given `t`'s type: `Int` for `f[A]` of
/// `def f[A]: Int`.
fn typed_type_apply(l: &mut Lower, t: TNodeId, fun: TNodeId, pt: Option<&Erased>) -> Result<TNodeId> {
    if !matches!(l.tpd.tree(fun), Tree::Ident { .. } | Tree::Select { .. } | Tree::Apply { .. }) {
        return typed(l, fun, pt);
    }
    let instance = l.u.widen(l.tpd.tpe(t));
    let call = typed(l, fun, None)?;
    if matches!(l.tpd.tree(call), Tree::Apply { .. }) {
        l.tpd.get_mut(call).tpe = Some(instance);
        retype_primitive_call(l, call);
    }
    Ok(pt.map_or(call, |pt| adapt(l, call, pt)))
}

/// Gives call `t`, if of an intersection type, the primitive type its method returns, as `Long` to
/// `b.num`, of type `Long & Int`, for `b: Box { def num: Int }` and `def num: Long` in `Box`.
fn retype_primitive_call(l: &mut Lower, t: TNodeId) {
    if !matches!(l.tpd.tree(t), Tree::Apply { .. }) {
        return;
    }
    let widened = l.u.widen(l.tpd.tpe(t));
    if !matches!(l.u.ty(widened), Type::And(..)) {
        return;
    }
    let erased = erased_type(l, t);
    if erased.is_primitive() {
        l.tpd.get_mut(t).tpe = Some(type_of(l, &erased));
    }
}

/// Whether `t` refers to a `Unit` value or getter of a class.
fn is_unit_member(l: &mut Lower, t: TNodeId) -> bool {
    let (Tree::Ident { .. } | Tree::Select { .. }, Some(s)) = (l.tpd.tree(t), l.tpd.sym(t)) else {
        return false;
    };
    let in_class = l.u.symbol(s).owner.is_some_and(|o| l.u.is_class(o));
    let info = l.u.info(s);
    let result = l.u.result_type(info);
    in_class && l.u.symbol(s).kind.is_term() && l.u.erase(result) == Erased::Unit
}

/// Types each child of `t` but `kept` against `pt`, rebuilding `t` in place.
fn typed_except(l: &mut Lower, t: TNodeId, kept: TNodeId, pt: Option<&Erased>) -> Result<()> {
    try_map_children(l, t, &mut |l, c| if c == kept { Ok(c) } else { typed(l, c, pt) }).map(drop)
}
