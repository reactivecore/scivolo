//! The trees the `VarHandle` rewrites make, each positioned when made, and the kinds of their types.

use crate::definitions::{FieldUpdaters, Primitive, applied, type_ref};
use crate::phases::lazy_trees;
use crate::{Lower, Result, unsupported};
use syntax::ast::Span;
use syntax::ast::constant::Constant;
use tasty::{SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree, constant_of};

/// The primitive of the class of `t` widened and dealiased, `None` for a reference (nscplugin's
/// `variableKind`).
pub fn kind(l: &mut Lower, t: TypeId) -> Option<Primitive> {
    let t = widened(l, t);
    let class = l.u.class_symbol(t)?;
    l.primitive_of_class(class)
}

/// `t` widened and dealiased.
pub fn widened(l: &mut Lower, t: TypeId) -> TypeId {
    let t = l.u.widen(t);
    l.u.dealias(t)
}

/// Whether `a` and `b`, widened and dealiased, are the same type.
pub fn same_type(l: &mut Lower, a: TypeId, b: TypeId) -> bool {
    let (a, b) = (widened(l, a), widened(l, b));
    l.u.is_subtype(a, b) && l.u.is_subtype(b, a)
}

pub fn is_unit(l: &Lower, t: TypeId) -> bool {
    let unit = l.u.defn().unit;
    matches!(*l.u.ty(t), tasty::Type::Sym(_, c) if c == unit)
}

/// `tree.asInstanceOf[to]`.
pub fn cast(l: &mut Lower, tree: TNodeId, to: TypeId) -> TNodeId {
    let fun = l.select(tree, l.defs.as_instance_of, Span::NONE);
    let fun = l.positioned(fun);
    let tpt = l.type_tree(to, Span::NONE);
    let cast = l.build().type_apply(fun, &[tpt], to, Span::NONE);
    l.positioned(cast)
}

/// `classOf[tpe]`.
pub fn class_of(l: &mut Lower, tpe: TypeId) -> TNodeId {
    let class = l.u.class_ref(tasty::defn::CLASS);
    let class = l.u.class_symbol(class).expect("java.lang.Class");
    let class = applied(l.u, class, vec![tpe]);
    let literal = l.tpd.node(Tree::ClassLiteral { tpe }, Span::NONE, Some(class), None);
    l.positioned(literal)
}

/// `classOf[tpe]`, `classOf[Unit]` for none.
pub fn class_of_or_unit(l: &mut Lower, tpe: Option<TypeId>) -> TNodeId {
    let unit = l.u.defn().unit;
    let tpe = tpe.unwrap_or_else(|| type_ref(l.u, unit));
    class_of(l, tpe)
}

pub fn int(l: &mut Lower, i: i32) -> TNodeId {
    let lit = l.build().literal(Constant::Int(i), Span::NONE);
    l.positioned(lit)
}

pub fn null(l: &mut Lower) -> TNodeId {
    l.null_literal(Span::NONE)
}

/// `{ stats; () }`, or `{ stats; null }` if `null_result`.
pub fn discarding(l: &mut Lower, call: TNodeId, null_result: bool) -> TNodeId {
    let expr = if null_result { null(l) } else { l.unit_literal(Span::NONE) };
    lazy_trees::block(l, &[call], expr)
}

/// `module.m(args)`, of method `name` of `module`'s class `class`.
pub fn static_call(
    l: &mut Lower,
    (module, class): (SymbolId, SymbolId),
    name: &str,
    args: &[TNodeId],
) -> Result<TNodeId> {
    let m = lazy_trees::method(l, class, name, Span::NONE)?;
    let qual = l.ident(module, Span::NONE);
    let qual = l.positioned(qual);
    Ok(lazy_trees::call(l, qual, m, args))
}

/// `BoxesRunTime.name(value)`; refused if the library lacks `BoxesRunTime`.
pub fn boxed(
    l: &mut Lower,
    defs: &crate::definitions::NativeVarHandles,
    name: &str,
    value: TNodeId,
) -> Result<TNodeId> {
    let Some(boxes) = defs.boxes else { return unsupported(l.tpd.span(value), "`BoxesRunTime` missing") };
    static_call(l, boxes, name, &[value])
}

/// `qual.name(args)`, of method `name` of `class`.
pub fn call_named(
    l: &mut Lower,
    qual: TNodeId,
    class: SymbolId,
    name: &str,
    args: &[TNodeId],
) -> Result<TNodeId> {
    let m = lazy_trees::method(l, class, name, Span::NONE)?;
    Ok(lazy_trees::call(l, qual, m, args))
}

/// The value of final constant `name` of the protocol object of class `class` (nscplugin's
/// `constant`).
pub fn protocol_value(l: &mut Lower, class: SymbolId, name: &str) -> Result<TNodeId> {
    let found = l.u.decls_named(class, name);
    let value = found.into_iter().find_map(|c| {
        let info = l.u.info(c);
        let info = l.u.result_type(info);
        match constant_of(l.u, info) {
            Some(Constant::Int(i)) => Some(i),
            _ => None,
        }
    });
    match value {
        Some(i) => Ok(int(l, i)),
        None => {
            unsupported(Span::NONE, format!("VarHandle protocol constant {name} without a constant type"))
        }
    }
}

/// `scala.scalanative.runtime.fromRawPtr[V](raw)`.
pub fn from_raw_ptr(l: &mut Lower, defs: &FieldUpdaters, value: TypeId, raw: TNodeId) -> Result<TNodeId> {
    let (module, class) = defs.runtime_package;
    let m = lazy_trees::method(l, class, "fromRawPtr", Span::NONE)?;
    let qual = l.ident(module, Span::NONE);
    let qual = l.positioned(qual);
    let fun = l.select(qual, m, Span::NONE);
    let fun = l.positioned(fun);
    let ptr = l.u.class_ref("scala.scalanative.unsafe.Ptr");
    let ptr = l.u.class_symbol(ptr).expect("scala.scalanative.unsafe.Ptr");
    let ptr = applied(l.u, ptr, vec![value]);
    let raw_ptr = type_ref(l.u, defs.field_ptr.raw_ptr);
    let binder = l.u.fresh_binder();
    let param = l.u.intern_name("rawptr");
    let instance = l.u.intern_method(binder, &[(param, raw_ptr)], ptr, false, false);
    let targ = l.type_tree(value, Span::NONE);
    let fun = l.build().type_apply(fun, &[targ], instance, Span::NONE);
    let fun = l.positioned(fun);
    let call = l.apply(fun, &[raw], ptr, Span::NONE);
    Ok(l.positioned(call))
}
