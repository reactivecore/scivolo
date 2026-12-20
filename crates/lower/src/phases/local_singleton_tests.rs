// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/TypeTestsCasts.scala
//! Type tests of singletons of local values, as `x.isInstanceOf[C.R.type]` of an enum `C` of the
//! enclosing method, made comparisons before the captured values are collected.

use super::first_transform::is_pure;
use super::local_free::is_term;
use super::type_tests::combined::both;
use super::type_tests::singletons::is_instance;
use super::walk::try_walk_class_up;
use crate::{Lower, Result};
use syntax::ast::Span;
use tasty::{Type, TypeId};
use typer::tpd::{TNodeId, Tree};

/// Rewrites the type tests in class definition `td` of singletons whose path starts at a local
/// value or object, alone or in an intersection or union, so that nested functions and classes
/// capture that value.
pub fn transform(l: &mut Lower, td: TNodeId) -> Result<()> {
    try_walk_class_up(l, td, &mut |l, t, _| rewrite(l, t))
}

/// Rewrites `t` if it tests any value for such a singleton or a name for such a combined type.
fn rewrite(l: &mut Lower, t: TNodeId) -> Result<()> {
    let Tree::TypeApply { fun, args } = *l.tpd.tree(t) else { return Ok(()) };
    if l.tpd.sym(fun) != Some(l.defs.is_instance_of) {
        return Ok(());
    }
    let Tree::Select { qualifier, .. } = *l.tpd.tree(fun) else { return Ok(()) };
    let target = l.tpd.tpe(l.tpd.items(args)[0]);
    let target = l.u.dealias(target);
    let name = matches!(l.tpd.tree(qualifier), Tree::Ident { .. }) && is_pure(l, qualifier);
    let combined = matches!(l.u.ty(target), Type::Or(..) | Type::And(..));
    if !tests_local_singleton(l, target) || combined && !name {
        return Ok(());
    }

    let span = l.tpd.span(t);
    let new = test(l, qualifier, target)?;
    let new = l.with_span(new, span);
    l.copy_node(t, new);
    l.tpd.get_mut(t).span = span;
    Ok(())
}

/// Checks whether a test for `tp` compares with a singleton whose path starts at a local value.
fn tests_local_singleton(l: &mut Lower, tp: TypeId) -> bool {
    let tp = l.u.dealias(tp);
    match *l.u.ty(tp) {
        Type::Or(a, b, _) | Type::And(a, b) => tests_local_singleton(l, a) || tests_local_singleton(l, b),
        _ => starts_local(l, tp),
    }
}

/// Checks whether `tp` is a path that starts at a value or object of a method.
fn starts_local(l: &Lower, tp: TypeId) -> bool {
    match *l.u.ty(tp) {
        Type::Sym(None, s) => is_term(l, s) && l.u.symbol(s).owner.is_some_and(|o| is_term(l, o)),
        Type::Sym(Some(p), s) => l.u.symbol(s).kind.is_term() && starts_local(l, p),
        Type::TermRef(p, _) => starts_local(l, p),
        _ => false,
    }
}

/// Tests `expr` for `target`: a comparison for a singleton of a local value, `isInstanceOf`
/// for any other part of a combined type.
fn test(l: &mut Lower, expr: TNodeId, target: TypeId) -> Result<TNodeId> {
    let target = l.u.dealias(target);
    if let Type::Or(a, b, _) | Type::And(a, b) = *l.u.ty(target) {
        let or = matches!(l.u.ty(target), Type::Or(..));
        return both(l, expr, (a, b), or, &mut test);
    }
    if starts_local(l, target)
        && let Some(test) = is_instance(l, expr, target, None)
    {
        return Ok(test);
    }
    let fun = l.select(expr, l.defs.is_instance_of, l.tpd.span(expr));
    let tpt = l.type_tree(target, Span::NONE);
    let args = l.tpd.list(&[tpt]);
    let boolean = l.u.class_ref(tasty::defn::BOOLEAN);
    Ok(l.tpd.node(Tree::TypeApply { fun, args }, Span::NONE, Some(boolean), Some(l.defs.is_instance_of)))
}
