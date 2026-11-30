// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/VarHandleInterop.scala
//! The binding of a field's address a `VarHandle` holds (the `binding` and `rawPtr` of nscplugin's
//! `rewriteVarHandleLookup`).

use super::trees::cast;
use crate::Lower;
use crate::definitions::{FieldPtr, NativeVarHandles, symbol, type_ref};
use crate::phases::lazy_trees;
use names::nme;
use syntax::ast::Span;
use tasty::tags::SYNTHETIC;
use tasty::{Flags, Kind, SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// The name of the binding's parameter.
const TARGET: &str = "varHandleTarget";

/// `{ (varHandleTarget: Object) => Intrinsics.classFieldRawPtr[C](varHandleTarget.asInstanceOf[C],
/// name) }` of `owner`, a `FieldBinding`, `C` class `target`.
pub fn binding(
    l: &mut Lower,
    defs: &NativeVarHandles,
    owner: SymbolId,
    target: TypeId,
    name: &str,
) -> TNodeId {
    let object = lazy_trees::object(l);
    let raw_ptr = type_ref(l.u, defs.field_ptr.raw_ptr);
    let anon = l.u.define(symbol(nme::ANON_FUN, Kind::Def, owner, Flags::default().with(SYNTHETIC)));
    let param = l.u.define(symbol(TARGET, Kind::Param, anon, Flags::default()));
    l.u.set_info(param, object);
    let binder = l.u.fresh_binder();
    let param_name = l.u.intern_name(TARGET);
    let info = l.u.intern_method(binder, &[(param_name, object)], raw_ptr, false, false);
    l.u.set_info(anon, info);

    let target_ref = l.ident(param, Span::NONE);
    let target_ref = l.positioned(target_ref);
    let receiver = cast(l, target_ref, target);
    let body = field_raw_ptr(l, &defs.field_ptr, target, receiver, name);
    let param_def = l.param_def(param, Span::NONE);
    let param_def = l.positioned(param_def);
    let tpt = l.type_tree(raw_ptr, Span::NONE);
    let def = l.method_def(anon, &[param_def], tpt, body, Span::NONE);
    let def = l.positioned(def);

    let meth_tpe = l.u.intern_type(tasty::Type::Sym(None, anon));
    let meth = l.build().ident(anon, meth_tpe, Span::NONE);
    let env = l.tpd.list(&[]);
    let binding = type_ref(l.u, defs.field_binding);
    let tpt = Some(l.type_tree(binding, Span::NONE));
    let closure = l.tpd.node(Tree::Closure { env, meth, tpt }, Span::NONE, Some(binding), None);
    let closure = l.positioned(closure);
    lazy_trees::block(l, &[def], closure)
}

/// `Intrinsics.classFieldRawPtr[C](receiver, name)`, `C` class `target`.
pub fn field_raw_ptr(
    l: &mut Lower,
    defs: &FieldPtr,
    target: TypeId,
    receiver: TNodeId,
    name: &str,
) -> TNodeId {
    let raw_ptr = type_ref(l.u, defs.raw_ptr);
    let qual = l.ident(defs.intrinsics, Span::NONE);
    let qual = l.positioned(qual);
    let fun = l.select(qual, defs.class_field_raw_ptr, Span::NONE);
    let fun = l.positioned(fun);
    let string = l.u.defn().string;
    let string = type_ref(l.u, string);
    let binder = l.u.fresh_binder();
    let params = [(l.u.intern_name("obj"), target), (l.u.intern_name("fieldName"), string)];
    let instance = l.u.intern_method(binder, &params, raw_ptr, false, false);
    let targ = l.type_tree(target, Span::NONE);
    let fun = l.build().type_apply(fun, &[targ], instance, Span::NONE);
    let fun = l.positioned(fun);
    let name = l.string_literal(name);
    let call = l.apply(fun, &[receiver, name], raw_ptr, Span::NONE);
    l.positioned(call)
}
