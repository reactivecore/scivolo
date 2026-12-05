// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeInfo.scala
//! `getClass` of a primitive value as its class constant (dotty's `constToLiteral` of
//! `pre.getClass()`).
#![allow(non_upper_case_globals)]

use super::first_transform::{is_literal, is_pure_with_by_name, literal, through};
use crate::Lower;
use names::nme;
use rustc_hash::FxHashSet;
use tasty::tags::CLASSconst;
use tasty::{PRIMITIVE_VALUE_CLASSES, SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree};

/// Makes `pre.getClass()` of a class constant type, or on a `pre` of a primitive value type, the
/// constant, after `pre` unless `pre` is a literal or a pure path not through objects `inits` nor
/// by-name parameters;
/// whether `t` is such a call.
pub fn fold(l: &mut Lower, t: TNodeId, inits: &FxHashSet<SymbolId>) -> bool {
    let Some(pre) = receiver(l, t) else { return false };
    let Some(class) = class_constant(l, t, pre) else { return false };
    let Some(lit) = literal(l.u, class) else { return false };
    l.tpd.get_mut(t).tpe = Some(class);
    let mut inner = pre;
    while let Tree::Typed { expr, .. } = *l.tpd.tree(inner) {
        inner = expr;
    }
    let pure = is_literal(l, inner) || is_pure_with_by_name(l, inner) && !through(l, inner, inits);
    let tree = if pure {
        lit
    } else {
        let (span, tpe) = (l.tpd.span(t), l.tpd.tpe(t));
        let expr = l.tpd.node(lit, span, Some(tpe), None);
        Tree::Block { stats: l.tpd.list(&[pre]), expr }
    };
    let node = l.tpd.get_mut(t);
    (node.tree, node.sym) = (tree, None);
    true
}

/// The class constant type of `t`, `pre.getClass()`: its type if one, else the class of `pre`'s
/// widened type if a primitive value class, as `x.getClass` on `x: T` typed before `T := Int`
/// (dotty's `ConstFold.Apply` when a later phase assigns the call its type again).
fn class_constant(l: &mut Lower, t: TNodeId, pre: TNodeId) -> Option<TypeId> {
    if let Some(result) = call_result(l, pre)
        && !is_primitive_value(l, result)
    {
        unfolded(l, t);
        return None;
    }
    let tpe = l.tpd.tpe(t);
    if matches!(l.u.ty(tpe), Type::Constant(CLASSconst, _)) {
        return Some(tpe);
    }
    let widened = l.tpd.tpe(pre);
    let widened = l.u.widen(widened);
    is_primitive_value(l, widened).then(|| l.u.intern_type(Type::Constant(CLASSconst, i64::from(widened.0))))
}

/// Whether `t` widens to a reference to a primitive value class, a match type not reduced.
fn is_primitive_value(l: &mut Lower, t: TypeId) -> bool {
    let widened = l.u.widen(t);
    if !matches!(l.u.ty(widened), Type::Sym(..) | Type::TypeRef(..)) {
        return false;
    }
    let Some(class) = l.u.class_symbol(widened) else { return false };
    PRIMITIVE_VALUE_CLASSES.contains(&l.u.full_name(class).as_str())
}

/// The result type of the method that call `pre` applies, before the call's type was simplified,
/// as dotty's `PostTyper` assigns it again, also as the result of blocks `{ stats; f(x) }`; none if
/// `pre` is not a full call.
fn call_result(l: &mut Lower, pre: TNodeId) -> Option<TypeId> {
    let mut pre = pre;
    while let Tree::Block { expr, .. } = *l.tpd.tree(pre) {
        pre = expr;
    }
    let Tree::Apply { fun, .. } = *l.tpd.tree(pre) else { return None };
    let fun_type = l.tpd.tpe(fun);
    let fun_type = l.u.widen(fun_type);
    let result = l.u.method(fun_type)?.result;
    l.u.method(result).is_none().then_some(result)
}

/// Gives `pre.getClass()` call `t` the type its method gives, not a class constant.
fn unfolded(l: &mut Lower, t: TNodeId) {
    let Tree::Apply { fun, .. } = *l.tpd.tree(t) else { return };
    let fun_type = l.tpd.tpe(fun);
    let fun_type = l.u.widen(fun_type);
    if let Some(m) = l.u.method(fun_type) {
        let result = m.result;
        l.tpd.get_mut(t).tpe = Some(result);
    }
}

/// `pre` if `t` is `pre.getClass()` of `Any`.
fn receiver(l: &Lower, t: TNodeId) -> Option<TNodeId> {
    let Tree::Apply { fun, args } = *l.tpd.tree(t) else { return None };
    let Tree::TypeApply { fun: select, .. } = *l.tpd.tree(fun) else { return None };
    let Tree::Select { qualifier, .. } = *l.tpd.tree(select) else { return None };
    let s = l.tpd.sym(select)?;
    let any_get_class = l.u.symbol(s).name == nme::GET_CLASS && l.u.symbol(s).owner == Some(l.u.defn().any);
    (any_get_class && l.tpd.items(args).is_empty()).then_some(qualifier)
}
