// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/PostInlineNativeInterop.scala
//! Atomic field updaters of a named field (nscplugin's `rewriteAtomicFieldUpdater`).

use super::binding::field_raw_ptr;
use super::lookup::{companion_field, erased, fail, instance_field, show};
use super::proven::{class_literal, enclosing_class, is_get_class};
use super::trees::{cast, from_raw_ptr, widened};
use crate::definitions::{FieldUpdaters, applied, symbol};
use crate::phases::lazy_trees;
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use names::nme;
use syntax::ast::Span;
use syntax::ast::constant::Constant;
use tasty::tags::{MUTABLE, PRIVATE, STATIC, SYNTHETIC};
use tasty::{Flags, Kind, SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// The factories the rewrite replaces, with the field's primitive type if not a reference.
pub const FACTORIES: [(&str, Option<&str>); 3] = [
    ("java.util.concurrent.atomic.AtomicIntegerFieldUpdater$.newUpdater", Some("scala.Int")),
    ("java.util.concurrent.atomic.AtomicLongFieldUpdater$.newUpdater", Some("scala.Long")),
    ("java.util.concurrent.atomic.AtomicReferenceFieldUpdater$.newUpdater", None),
];

/// The name of the binding's parameter.
const TARGET: &str = "atomicFieldTarget";

/// The annotation of a volatile field.
const VOLATILE: &str = "scala.volatile";

/// The full name of `m`'s factory and its field type, if `m` is one of `FACTORIES`.
pub fn factory(l: &Lower, m: SymbolId) -> Option<(&'static str, Option<&'static str>)> {
    let name = l.u.full_name(m);
    FACTORIES.into_iter().find(|&(f, _)| f == name)
}

/// Rewrites `newUpdater(classOf[C], "f")` (`classOf[C], classOf[V], "f"` of a reference updater)
/// `app`, owned by `owner`, to `AtomicFieldUpdater.createIntegerFieldUpdater[C]({
/// (atomicFieldTarget: Object) => fromRawPtr[Int](Intrinsics.classFieldRawPtr[C](
/// atomicFieldTarget.asInstanceOf[C], "f")) })`, `createLongFieldUpdater` and
/// `createReferenceFieldUpdater[C, V]` alike; `primitive` the field type of the factory.
///
/// Reports nscplugin's errors, `None`, for a name or class that is not a literal, a field
/// missing, static, not a volatile variable, of another type or private to another class.
pub fn rewrite(
    l: &mut Lower,
    defs: &FieldUpdaters,
    (app, owner): (TNodeId, SymbolId),
    args: &[TNodeId],
    primitive: Option<&str>,
) -> Result<Option<TNodeId>> {
    let span = l.tpd.span(app);
    let (Some(&class_arg), Some(&name_arg)) = (args.first(), args.last()) else { return Ok(None) };
    let Tree::Literal { value: Constant::String(units) } = l.tpd.tree(l.tpd.strip_typed(name_arg)) else {
        return fail(l, l.tpd.span(name_arg), "Atomic field updater field name must be a literal string");
    };
    let name = String::from_utf16_lossy(units);
    let Some(target) = class_literal(l, class_arg) else {
        if is_get_class(l, class_arg) {
            return unsupported(span, "atomic field updaters of a class given by `getClass`");
        }
        let msg = "Atomic field updater class must be a literal classOf[T] expression or getClass on a statically typed value";
        return fail(l, l.tpd.span(class_arg), msg);
    };
    let class = l.u.class_symbol(target).expect("a class literal's class");
    let Some(f) = instance_field(l, class, &name).or_else(|| companion_field(l, class, &name)) else {
        let shown = show(l, class);
        return fail(l, span, format!("{shown} does not contain field {name}"));
    };

    if has(l.u, f, STATIC) {
        return fail(l, span, format!("Atomic field updater cannot target static field {name}"));
    }
    if !has(l.u, f, MUTABLE) || !l.u.is_annotated(f, VOLATILE) {
        return fail(l, span, format!("Atomic field updater requires a volatile mutable field {name}"));
    }
    let expected = match primitive {
        Some(p) => Some(l.u.class_ref(p)),
        None => args.get(1).filter(|_| args.len() == 3).and_then(|&a| class_literal(l, a)),
    };
    let Some(expected) = expected else {
        let at = l.tpd.span(args[1.min(args.len() - 1)]);
        return fail(
            l,
            at,
            "Atomic reference field updater value class must be a literal classOf[T] expression",
        );
    };
    let info = l.u.info(f);
    let info = l.u.result_type(info);
    let field_type = widened(l, info);
    if erased(l, field_type) != erased(l, expected) {
        let (e, g) = (l.u.show(expected), l.u.show(field_type));
        let msg = format!("Atomic field updater type does not match field {name}, expected {e} but got {g}");
        return fail(l, span, msg);
    }
    let field_class = l.u.symbol(f).owner.expect("a field's class");
    let used_from = enclosing_class(l, owner);
    if has(l.u, f, PRIVATE) && used_from != Some(field_class) {
        let (private_to, used_from) =
            (show(l, field_class), used_from.map(|c| show(l, c)).unwrap_or_default());
        let msg = format!(
            "Atomic field updater cannot access field {name}: it is private to {private_to} but used from {used_from}"
        );
        return fail(l, span, msg);
    }

    let binding = binding(l, defs, owner, (target, expected), &name)?;
    let targs = if primitive.is_some() { vec![target] } else { vec![target, expected] };
    Ok(Some(factory_call(l, defs, app, targs, binding, primitive)?))
}

/// `AtomicFieldUpdater.create<Kind>FieldUpdater[targs](binding)`, of the type of `app`.
fn factory_call(
    l: &mut Lower,
    defs: &FieldUpdaters,
    app: TNodeId,
    targs: Vec<TypeId>,
    binding: TNodeId,
    primitive: Option<&str>,
) -> Result<TNodeId> {
    let kind = match primitive {
        Some(p) if p.ends_with("Int") => "Integer",
        Some(_) => "Long",
        None => "Reference",
    };
    let m =
        lazy_trees::method(l, defs.factories_class, &format!("create{kind}FieldUpdater"), l.tpd.span(app))?;
    let fun = l.ident(m, Span::NONE);
    let fun = l.positioned(fun);
    let result = l.tpd.tpe(app);
    let binder = l.u.fresh_binder();
    let binding_ty = l.tpd.tpe(binding);
    let param = l.u.intern_name("binding");
    let instance = l.u.intern_method(binder, &[(param, binding_ty)], result, false, false);
    let targs: Vec<TNodeId> = targs.into_iter().map(|t| l.type_tree(t, Span::NONE)).collect();
    let fun = l.build().type_apply(fun, &targs, instance, Span::NONE);
    let fun = l.positioned(fun);
    let call = l.apply(fun, &[binding], result, Span::NONE);
    Ok(l.positioned(call))
}

/// `{ (atomicFieldTarget: Object) => fromRawPtr[V](Intrinsics.classFieldRawPtr[C](
/// atomicFieldTarget.asInstanceOf[C], name)) }` of `owner`, a `Function1[Object, Object]`.
fn binding(
    l: &mut Lower,
    defs: &FieldUpdaters,
    owner: SymbolId,
    (target, value): (TypeId, TypeId),
    name: &str,
) -> Result<TNodeId> {
    let object = lazy_trees::object(l);
    let anon = l.u.define(symbol(nme::ANON_FUN, Kind::Def, owner, Flags::default().with(SYNTHETIC)));
    let param = l.u.define(symbol(TARGET, Kind::Param, anon, Flags::default()));
    l.u.set_info(param, object);
    let binder = l.u.fresh_binder();
    let param_name = l.u.intern_name(TARGET);
    let info = l.u.intern_method(binder, &[(param_name, object)], object, false, false);
    l.u.set_info(anon, info);

    let target_ref = l.ident(param, Span::NONE);
    let target_ref = l.positioned(target_ref);
    let receiver = cast(l, target_ref, target);
    let raw = field_raw_ptr(l, &defs.field_ptr, target, receiver, name);
    let body = from_raw_ptr(l, defs, value, raw)?;
    let param_def = l.param_def(param, Span::NONE);
    let param_def = l.positioned(param_def);
    let tpt = l.type_tree(object, Span::NONE);
    let def = l.method_def(anon, &[param_def], tpt, body, Span::NONE);
    let def = l.positioned(def);

    let meth_tpe = l.u.intern_type(tasty::Type::Sym(None, anon));
    let meth = l.build().ident(anon, meth_tpe, Span::NONE);
    let env = l.tpd.list(&[]);
    let function1 = l.u.class_ref("scala.Function1");
    let function1 = l.u.class_symbol(function1).expect("scala.Function1");
    let closure_ty = applied(l.u, function1, vec![object, object]);
    let closure = l.tpd.node(Tree::Closure { env, meth, tpt: None }, Span::NONE, Some(closure_ty), None);
    let closure = l.positioned(closure);
    Ok(lazy_trees::block(l, &[def], closure))
}
