// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/TypeTestsCasts.scala
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Type tests and casts as dotty's `TypeTestsCasts` erases them: `x.isInstanceOf[T]` as a null
//! check if it holds statically in a match, a constant for a primitive value, else as a test of
//! `T`'s erased class, a value class itself, the box class for a primitive; casts in
//! `as_instance_of.rs`.

pub(super) mod as_instance_of;
pub(super) mod combined;
pub(super) mod not_null;
pub(super) mod primitive_conversion;
mod runtime_tests;
pub(super) mod singletons;

use super::adapt::erased_type;
use super::casts::type_of;
use crate::{Lower, Result, unsupported};
use syntax::ast::Span;
use tasty::{Erased, Type};
use typer::tpd::{TNodeId, Tree};

/// Whether `t` is a type test or cast `x.isInstanceOf[T]`, `x.$isInstanceOf$[T]`,
/// `x.asInstanceOf[T]` or `x.$asInstanceOf$[T]`.
pub fn is_test_or_cast(l: &Lower, t: TNodeId) -> bool {
    let Tree::TypeApply { fun, .. } = *l.tpd.tree(t) else { return false };
    let d = &l.defs;
    l.tpd
        .sym(fun)
        .is_some_and(|s| [d.is_instance_of, d.type_test, d.as_instance_of, d.type_cast].contains(&s))
}

/// Makes type test or cast `t` its erased form, at `t`'s span; `$asInstanceOf$` as
/// `asInstanceOf`.
pub fn intercept(l: &mut Lower, t: TNodeId) -> Result<()> {
    let Tree::TypeApply { fun, args } = *l.tpd.tree(t) else { unreachable!("a type application") };
    if l.tpd.sym(fun) == Some(l.defs.type_cast) {
        l.tpd.get_mut(fun).sym = Some(l.defs.as_instance_of);
    }
    let span = l.tpd.span(t);
    let Some(expr) = receiver(l, fun) else {
        return unsupported(span, "type tests and casts without a receiver");
    };
    let tpt = l.tpd.items(args)[0];
    let target = l.tpd.tpe(tpt);
    let new = if l.tpd.sym(fun) == Some(l.defs.as_instance_of) {
        as_instance_of::cast(l, t, expr, tpt)?
    } else {
        let in_match = l.tpd.sym(fun) == Some(l.defs.type_test);
        let site = Site { in_match, flag_unrelated: !l.inlined.expanded.contains(&t) };
        type_test(l, expr, target, site, span)?
    };
    if new != t {
        let inlined_arg = new == expr && super::drop_inlined::is_inlined(l, expr);
        let span = if inlined_arg { l.tpd.span(expr) } else { span };
        l.copy_node(t, new);
        l.tpd.get_mut(t).span = span;
    }
    Ok(())
}

/// Determines the value tested or cast by `fun`: the qualifier of `x.isInstanceOf`, the one a
/// bare `isInstanceOf` leaves implicit.
fn receiver(l: &mut Lower, fun: TNodeId) -> Option<TNodeId> {
    match *l.tpd.tree(fun) {
        Tree::Select { qualifier, .. } => Some(qualifier),
        Tree::Ident { .. } => super::ident_prefix::ident_prefix(l, fun, l.tpd.span(fun)),
        _ => None,
    }
}

/// Where a type test is.
#[derive(Clone, Copy)]
pub struct Site {
    /// Whether the test is that of a pattern, `$isInstanceOf$`.
    pub in_match: bool,
    /// Whether a test that never holds is reported: not in an inline expansion, nor for an
    /// operand of a union.
    pub flag_unrelated: bool,
}

/// `expr.isInstanceOf[target]` erased (dotty's `transformTypeTest`).
fn type_test(l: &mut Lower, expr: TNodeId, target: tasty::TypeId, site: Site, span: Span) -> Result<TNodeId> {
    if let Some(what) = super::outer_tests::unsupported_test(l, target, site.in_match) {
        return unsupported(span, what);
    }
    let dealiased = l.u.dealias(target);
    if let Type::Or(a, b, _) | Type::And(a, b) = *l.u.ty(dealiased) {
        let or = matches!(l.u.ty(dealiased), Type::Or(..));
        let site = Site { flag_unrelated: site.flag_unrelated && !or, ..site };
        return combined::test(l, expr, (a, b), or, site, span);
    }
    if let Some(test) = runtime_tests::array_test(l, expr, dealiased, span)? {
        return Ok(test);
    }
    if let Some(test) = runtime_tests::tuple_test(l, expr, dealiased, span) {
        return Ok(test);
    }
    if singletons::has_value_class_this(l, dealiased) {
        return unsupported(span, "type tests of this.type of value classes");
    }
    if let Some(test) = singletons::is_instance(l, expr, dealiased, None) {
        return Ok(l.with_span(test, span));
    }
    let widened = l.u.widen(target);
    let dealiased = l.u.dealias(widened);
    if matches!(l.u.ty(dealiased), Type::Or(..) | Type::And(..)) {
        return unsupported(span, "type tests of unions or intersections of singletons");
    }
    let test = l.u.erase_boxed(target).boxing_unit();
    if is_singleton_class(l, dealiased)
        || !(matches!(test, Erased::Class(_) | Erased::Array(_)) || test.is_primitive())
    {
        return unsupported(span, "type tests of singletons, Null or Nothing");
    }
    is_instance_of(l, expr, test.clone(), &test, site, span)
}

/// Whether `t` is `Singleton`, possibly refined, which erases to `Object` but tests for no class.
fn is_singleton_class(l: &mut Lower, t: tasty::TypeId) -> bool {
    match *l.u.ty(t) {
        Type::Refined(parent, ..) | Type::Rec(_, parent) => is_singleton_class(l, parent),
        _ => l.u.class_symbol(t) == Some(l.u.defn().singleton),
    }
}

/// `expr` tested for erased class `test`, `unboxed` the primitive tested for if `test` is its box
/// class (dotty's `transformIsInstanceOf`).
fn is_instance_of(
    l: &mut Lower,
    expr: TNodeId,
    test: Erased,
    unboxed: &Erased,
    site: Site,
    span: Span,
) -> Result<TNodeId> {
    let widened = l.u.widen(l.tpd.tpe(expr));
    let found = match l.u.erase_boxed(widened) {
        e if e.is_primitive() => Some(e),
        Erased::Class(_) | Erased::Array(_)
            if matches!(erased_type(l, expr), Erased::Class(_) | Erased::Array(_) | Erased::Value(..)) =>
        {
            None
        }
        e @ (Erased::Null | Erased::Nothing) if erased_type(l, expr) == e => None,
        Erased::Unit if site.in_match && boxed_unit_conforms(l, &test) => return Ok(constant(l, expr, true)),
        Erased::Unit => Some(Erased::Unit),
        _ => return unsupported(span, "type tests of primitive values"),
    };
    let expr_tpe = l.tpd.tpe(expr);
    let test_tpe = type_of(l, &test);
    let boxed = found.as_ref().and_then(Erased::primitive_class).map(|p| l.u.class_ref(p.boxed));
    let array = matches!(test, Erased::Array(_));
    if site.in_match && !array && conforms_to_test(l, boxed.unwrap_or(expr_tpe), test_tpe) {
        if not_null::is_not_null(l, expr_tpe, false) {
            return Ok(constant(l, expr, true));
        }
        let mut null = l.null_literal(Span::NONE);
        if l.options.explicit_nulls {
            let object = l.u.class_ref(tasty::defn::OBJECT);
            let tpt = l.type_tree(object, Span::NONE);
            null = l.tpd.node(Tree::Typed { expr: null, tpt }, Span::NONE, Some(object), None);
        }
        let ne = l.select(expr, l.defs.ne, Span::NONE);
        let ne = l.positioned(ne);
        let boolean = l.u.class_ref(tasty::defn::BOOLEAN);
        let test = l.apply(ne, &[null], boolean, Span::NONE);
        return Ok(l.positioned(test));
    }
    if let Some(why) = super::sensical::never_instance(l, expr_tpe, &test, unboxed) {
        let at = Some(l.tpd.span(expr)).filter(|s| s.exists()).unwrap_or(span);
        super::sensical::report_never(l, at, why, site);
        return Ok(constant(l, expr, false));
    }
    if let Some(f) = &found
        && test.is_primitive()
    {
        let name = |e: &Erased| e.primitive_class().map_or("", |p| p.full_name);
        if !super::sensical::might_be_subtype_at_runtime(l, name(&test), name(f)) {
            return Ok(constant(l, expr, test == *f));
        }
    }
    if found.is_some() && !(matches!(test, Erased::Class(_)) || test.is_primitive()) {
        return unsupported(span, "type tests of primitive values");
    }
    if test.is_primitive() {
        let boxed = test.primitive_class().expect("a primitive's box class").boxed;
        return is_instance_of(l, expr, Erased::Class(boxed.into()), &test, site, span);
    }
    let tested = type_of(l, &test);
    let fun = l.select(expr, l.defs.is_instance_of, l.tpd.span(expr));
    let tpt = l.type_tree(tested, Span::NONE);
    let args = l.tpd.list(&[tpt]);
    let boolean = l.u.class_ref(tasty::defn::BOOLEAN);
    Ok(l.tpd.node(Tree::TypeApply { fun, args }, span, Some(boolean), Some(l.defs.is_instance_of)))
}

/// Whether a boxed `Unit` conforms to erased class `test`, as dotty boxes a `Unit` scrutinee.
fn boxed_unit_conforms(l: &mut Lower, test: &Erased) -> bool {
    let boxed = type_of(l, &Erased::boxed_unit());
    let test = type_of(l, test);
    conforms_to_test(l, boxed, test)
}

/// Whether `tpe` conforms to `test`, an erased class type; a parameterized Java class is a raw
/// type there, which a type deriving from the class conforms to (dotty's `compareNamed`).
fn conforms_to_test(l: &mut Lower, tpe: tasty::TypeId, test: tasty::TypeId) -> bool {
    if l.u.is_subtype(tpe, test) {
        return true;
    }
    let widened = l.u.widen(tpe);
    if let Type::Or(a, b, _) = *l.u.ty(widened) {
        return conforms_to_test(l, a, test) && conforms_to_test(l, b, test);
    }
    let Some(c) = l.u.class_symbol(test) else { return false };
    let java = l.u.is_from_jdk_jars(c) || super::mixin::is_jdk(l, c) || l.u.is_java_defined(c);
    java && !l.u.type_params(c).is_empty() && l.u.base_type(widened, c).is_some()
}

/// Boolean `value`, after `expr` unless it is a literal or a pure path (dotty's `constant`).
fn constant(l: &mut Lower, expr: TNodeId, value: bool) -> TNodeId {
    let span = l.tpd.span(expr);
    let lit = l.boolean_literal(value);
    let literal = matches!(l.tpd.tree(expr), Tree::Literal { .. } | Tree::ClassLiteral { .. });
    if literal || super::first_transform::is_pure(l, expr) {
        return l.with_span(lit, span);
    }
    let block = l.block(&[expr], lit, Span::NONE);
    let block = l.positioned(block);
    l.with_span(block, span)
}
