// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/TypeTestsCasts.scala
//! Type tests of singletons of local values, as `x.isInstanceOf[C.R.type]` of an enum `C` of the
//! enclosing method, and of `this` and its members, made comparisons before the captured values
//! and the references to enclosing instances are collected.

use super::eval_once::eval_once;
use super::first_transform::is_pure;
use super::local_free::is_term;
use super::type_tests::combined::both;
use super::type_tests::singletons::{is_instance, singleton_in};
use super::walk::try_walk_class_up;
use crate::{Lower, Result};
use syntax::ast::Span;
use tasty::{Kind, SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree};

/// Rewrites the type tests in class definition `td` of singletons whose path starts at a local
/// value or object or at `this`, alone or in an intersection or union, so that nested functions
/// and classes capture that value or instance.
pub fn transform(l: &mut Lower, td: TNodeId) -> Result<()> {
    try_walk_class_up(l, td, &mut |l, t, owner| rewrite(l, t, owner))
}

/// Rewrites `t`, owned by `owner`, if it is a type test, of the program or of a pattern, for such
/// a singleton or combined type; a combined type tests a value other than a name evaluated once,
/// but not a constant, which is left as it is.
fn rewrite(l: &mut Lower, t: TNodeId, owner: SymbolId) -> Result<()> {
    let Tree::TypeApply { fun, args } = *l.tpd.tree(t) else { return Ok(()) };
    let Some(method) = l.tpd.sym(fun).filter(|&m| m == l.defs.is_instance_of || m == l.defs.type_test) else {
        return Ok(());
    };
    let Tree::Select { qualifier, .. } = *l.tpd.tree(fun) else { return Ok(()) };
    let target = l.tpd.tpe(l.tpd.items(args)[0]);
    let target = l.u.dealias(target);
    let name = matches!(l.tpd.tree(qualifier), Tree::Ident { .. }) && is_pure(l, qualifier);
    let combined = matches!(l.u.ty(target), Type::Or(..) | Type::And(..));
    let once = combined && !name;
    if !tests_local_singleton(l, target) || once && is_pure(l, qualifier) {
        return Ok(());
    }

    let span = l.tpd.span(t);
    let new = if once {
        let (ev, def) = eval_once(l, qualifier, owner);
        let def = l.positioned(def);
        let value = l.ident(ev, Span::NONE);
        let test = test(l, value, target, (method, owner))?;
        let block = l.block(&[def], test, Span::NONE);
        l.positioned(block)
    } else {
        test(l, qualifier, target, (method, owner))?
    };
    let new = l.with_span(new, span);
    l.copy_node(t, new);
    l.tpd.get_mut(t).span = span;
    Ok(())
}

/// Checks whether a test for `tp` compares with a singleton whose path starts at a local value or `this`.
fn tests_local_singleton(l: &mut Lower, tp: TypeId) -> bool {
    let tp = l.u.dealias(tp);
    match *l.u.ty(tp) {
        Type::Or(a, b, _) | Type::And(a, b) => tests_local_singleton(l, a) || tests_local_singleton(l, b),
        _ => starts_local(l, tp),
    }
}

/// Checks whether `tp` is a path that starts at a value or object of a method or at `this`.
fn starts_local(l: &mut Lower, tp: TypeId) -> bool {
    match *l.u.ty(tp) {
        Type::Sym(None, s) => is_term(l, s) && l.u.symbol(s).owner.is_some_and(|o| is_term(l, o)),
        Type::Sym(Some(p), s) => l.u.symbol(s).kind.is_term() && starts_local(l, p),
        Type::TermRef(p, _) => starts_local(l, p),
        Type::This(c) => l.u.class_symbol(c).is_some_and(|c| l.u.symbol(c).kind == Kind::Class),
        _ => false,
    }
}

/// Tests `expr` in `owner` for `target`: a comparison for such a singleton, type test `method` for
/// any other part of a combined type.
fn test(
    l: &mut Lower,
    expr: TNodeId,
    target: TypeId,
    (method, owner): (SymbolId, SymbolId),
) -> Result<TNodeId> {
    let target = l.u.dealias(target);
    if let Type::Or(a, b, _) | Type::And(a, b) = *l.u.ty(target) {
        let or = matches!(l.u.ty(target), Type::Or(..));
        return both(l, expr, (a, b), or, &mut |l, e, t| test(l, e, t, (method, owner)));
    }
    if starts_local(l, target)
        && let Some(value) = singleton_in(l, target, Some(owner))
        && let Some(test) = is_instance(l, expr, target, Some(value))
    {
        return Ok(test);
    }
    let fun = l.select(expr, method, l.tpd.span(expr));
    let tpt = l.type_tree(target, Span::NONE);
    let args = l.tpd.list(&[tpt]);
    let boolean = l.u.class_ref(tasty::defn::BOOLEAN);
    Ok(l.tpd.node(Tree::TypeApply { fun, args }, Span::NONE, Some(boolean), Some(method)))
}
