// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/VarHandleInterop.scala
//! A field's `VarHandle` lookup (nscplugin's `rewriteVarHandleLookup`).

use super::binding::binding;
use super::proven::{class_literal, enclosing_class, proven_lookup};
use super::trees::{cast, class_of, widened};
use crate::definitions::{NativeVarHandles, PRIMITIVES, type_ref};
use crate::phases::lazy_trees;
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use syntax::ast::Span;
use syntax::ast::constant::Constant;
use tasty::tags::{MUTABLE, STATIC};
use tasty::{Erased, Kind, SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// Rewrites lookup `app`, owned by `owner`, of `args` to a handle of field `f` of class `C`:
/// `VarHandle.createLongHandle({ (varHandleTarget: Object) =>
/// Intrinsics.classFieldRawPtr[C](varHandleTarget.asInstanceOf[C], "f") }, classOf[C])`, through
/// the factory of the field's erased kind; the reference handle's also takes the field's class.
///
/// Reports nscplugin's errors, `None`, for a lookup not of `MethodHandles.lookup()` or a
/// `privateLookupIn(classOf[D], MethodHandles.lookup())`, a class, name or type that is not a
/// literal, a field missing, static, immutable, of another type or not of the lookup's class.
/// Refuses Java fields.
pub fn rewrite(
    l: &mut Lower,
    defs: &NativeVarHandles,
    (app, owner): (TNodeId, SymbolId),
    args: &[TNodeId],
) -> Result<Option<TNodeId>> {
    let span = l.tpd.span(app);
    let Tree::Apply { fun, .. } = *l.tpd.tree(app) else { return Ok(None) };
    let lookup_class = match *l.tpd.tree(fun) {
        Tree::Select { qualifier, .. } => proven_lookup(l, defs, qualifier, owner),
        _ => None,
    };
    let Some(lookup_class) = lookup_class else {
        return fail(
            l,
            span,
            "VarHandle requires a direct MethodHandles.lookup() with proven lookup privileges",
        );
    };
    let &[class_arg, name_arg, type_arg] = args else {
        return fail(l, span, "VarHandle lookup requires class, field name, and field type");
    };
    let Some(target) = class_literal(l, class_arg) else {
        return fail(l, l.tpd.span(class_arg), "VarHandle class must be a literal classOf[T] expression");
    };
    let Tree::Literal { value: Constant::String(units) } = l.tpd.tree(l.tpd.strip_typed(name_arg)) else {
        return fail(l, l.tpd.span(name_arg), "VarHandle field name must be a literal string");
    };
    let name = String::from_utf16_lossy(units);
    let Some(expected) = class_literal(l, type_arg) else {
        return fail(l, l.tpd.span(type_arg), "VarHandle field type must be a literal classOf[T] expression");
    };

    let class = l.u.class_symbol(target).expect("a class literal's class");
    let Some(f) = instance_field(l, class, &name).or_else(|| companion_field(l, class, &name)) else {
        let shown = show(l, class);
        return fail(l, span, format!("{shown} does not contain field {name}"));
    };
    if has(l.u, f, STATIC) {
        return fail(l, span, format!("VarHandle instance lookup cannot target static field {name}"));
    }
    if !has(l.u, f, MUTABLE) {
        return fail(l, span, format!("VarHandle requires a mutable field {name}"));
    }
    let info = l.u.info(f);
    let info = l.u.result_type(info);
    let field_type = widened(l, info);
    if erased(l, field_type) != erased(l, expected) {
        let (e, g) = (l.u.show(expected), l.u.show(field_type));
        return fail(
            l,
            span,
            format!("VarHandle type does not match field {name}, expected {e} but got {g}"),
        );
    }
    if l.u.is_java_defined(f) {
        return unsupported(span, "`VarHandle`s of Java fields");
    }
    let field_class = l.u.symbol(f).owner.expect("a field's class");
    if field_class != lookup_class {
        let (private_to, used_from) = (show(l, field_class), enclosing_class(l, owner).map(|c| show(l, c)));
        let used_from = used_from.unwrap_or_default();
        let msg = format!(
            "VarHandle cannot access field {name}: it is private to {private_to} but used from {used_from}"
        );
        return fail(l, span, msg);
    }

    let binding = binding(l, defs, owner, target, &name);
    let mut args = vec![binding, class_of(l, target)];
    let factory = match erased(l, field_type) {
        Erased::Prim(c) => PRIMITIVES.iter().find(|&&(_, p)| p == c).map(|&(n, _)| n),
        _ => None,
    };
    if factory.is_none() {
        args.push(class_of(l, field_type));
    }
    let factory = format!("create{}Handle", factory.unwrap_or("Reference"));
    let factory = lazy_trees::method(l, defs.factories_class, &factory, span)?;
    let fun = l.ident(factory, Span::NONE);
    let fun = l.positioned(fun);
    let native = type_ref(l.u, defs.native);
    let handle = l.apply(fun, &args, native, Span::NONE);
    let handle = l.positioned(handle);
    let var_handle = type_ref(l.u, defs.var_handle);
    Ok(Some(cast(l, handle, var_handle)))
}

/// Reports `message` at `span`, the lookup left as it is.
pub fn fail(l: &mut Lower, span: Span, message: impl Into<String>) -> Result<Option<TNodeId>> {
    l.report_error(span, message.into());
    Ok(None)
}

/// The first field named `name` of class `c` or its base classes.
pub fn instance_field(l: &mut Lower, c: SymbolId, name: &str) -> Option<SymbolId> {
    let mut bases = l.u.linearization(c);
    if bases.first() != Some(&c) {
        bases.insert(0, c);
    }
    bases.into_iter().find_map(|b| named_field(l, b, name))
}

/// The field named `name` of the companion object of class `c`.
pub fn companion_field(l: &mut Lower, c: SymbolId, name: &str) -> Option<SymbolId> {
    let module = l.u.companion_module(c)?;
    let class = l.u.module_class(module)?;
    named_field(l, class, name)
}

/// The value declared by `class` named `name`, decoded or encoded.
fn named_field(l: &mut Lower, class: SymbolId, name: &str) -> Option<SymbolId> {
    let decls = l.u.decls(class).unwrap_or_default();
    decls.into_iter().find(|&d| {
        let s = l.u.symbol(d);
        s.kind == Kind::Val && (s.name == name || tasty::encode(&s.name) == name)
    })
}

/// The erasure of `t`, a value class's its class (dotty's `TypeErasure.erasure`).
pub fn erased(l: &mut Lower, t: TypeId) -> Erased {
    match l.u.erase_value(t) {
        Erased::Value(class, _) => Erased::Class(class),
        e => e,
    }
}

/// Class `c` as dotty shows it: `class C`, `trait T`, `object O`.
pub fn show(l: &Lower, c: SymbolId) -> String {
    let name = l.u.symbol(c).name.clone();
    match () {
        _ if l.is_object_class(c) => format!("object {}", name.strip_suffix('$').unwrap_or(&name)),
        _ if l.u.is_trait(c) => format!("trait {name}"),
        _ => format!("class {name}"),
    }
}
