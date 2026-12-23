// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/TypeTestsCasts.scala
//! Type tests of unions and intersections: `x.isInstanceOf[A | B]` as `x.isInstanceOf[A] ||
//! x.isInstanceOf[B]`, `&&` for `A & B`, a value other than a name evaluated once into `ev$N`
//! (dotty's `transformTypeTest`).

use super::type_test;
use crate::phases::eval_once::eval_once;
use crate::phases::first_transform::is_pure;
use crate::{Lower, Result, unsupported};
use names::nme;
use syntax::ast::Span;
use tasty::TypeId;
use typer::tpd::{TNodeId, Tree};

/// `expr` tested for both `parts` of a union if `or`, else of an intersection.
pub fn test(
    l: &mut Lower,
    expr: TNodeId,
    parts: (TypeId, TypeId),
    or: bool,
    in_match: bool,
    span: Span,
) -> Result<TNodeId> {
    if matches!(l.tpd.tree(expr), Tree::Ident { .. }) && is_pure(l, expr) {
        return both(l, expr, parts, or, &mut |l, e, t| type_test(l, e, t, in_match, span));
    }
    let Some(owner) = l.erasure.owner.filter(|_| !is_pure(l, expr)) else {
        return unsupported(span, "type tests of unions or intersections of paths other than names");
    };
    let (ev, def) = eval_once(l, expr, owner);
    let def = l.positioned(def);
    let value = l.ident(ev, Span::NONE);
    let test = both(l, value, parts, or, &mut |l, e, t| type_test(l, e, t, in_match, span))?;
    let block = l.block(&[def], test, Span::NONE);
    Ok(l.positioned(block))
}

/// Name `expr` tested by `test` for both `parts` of a union if `or`, else of an intersection.
pub fn both<'a>(
    l: &mut Lower<'a>,
    expr: TNodeId,
    parts: (TypeId, TypeId),
    or: bool,
    test: &mut dyn FnMut(&mut Lower<'a>, TNodeId, TypeId) -> Result<TNodeId>,
) -> Result<TNodeId> {
    let Tree::Ident { name } = *l.tpd.tree(expr) else { unreachable!("a name") };
    let left = test(l, expr, parts.0)?;
    let n = l.tpd.get(expr);
    let (expr_span, tpe, sym) = (n.span, n.tpe, n.sym);
    let other = l.tpd.node(Tree::Ident { name }, expr_span, tpe, sym);
    let right = test(l, other, parts.1)?;
    let boolean = l.u.class_ref(tasty::defn::BOOLEAN);
    let boolean = l.u.class_symbol(boolean).expect("`Boolean`");
    let op = if or { nme::ZOR } else { nme::ZAND };
    let op = l.u.decl(boolean, op).ok().and_then(|ms| ms.into_iter().next()).expect("a `Boolean` operator");
    Ok(l.call(left, op, &[right]))
}
