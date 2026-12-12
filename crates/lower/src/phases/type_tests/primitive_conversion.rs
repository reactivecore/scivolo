// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala

use super::as_instance_of::is_boxed_target;
use crate::Lower;
use crate::phases::casts::conforms;
use syntax::ast::Span;
use syntax::diag::Phase;
use tasty::{Erased, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// `expr.toX` for `expr` of erased primitive type `from`, converted to primitive `to`, if the
/// class of `from` has that method (dotty's `primitiveConversion`).
pub fn primitive_conversion(l: &mut Lower, expr: TNodeId, from: &Erased, to: &Erased) -> Option<TNodeId> {
    let method = conversion(l, from, to)?;
    if from == to {
        return None;
    }
    let select = l.select(expr, method, Span::NONE);
    Some(l.positioned(select))
}

/// The method `toX` of the class of erased primitive type `from` converting to primitive `to`.
fn conversion(l: &mut Lower, from: &Erased, to: &Erased) -> Option<SymbolId> {
    let class = l.u.class_ref(from.primitive_class()?.full_name);
    let class = l.u.class_symbol(class)?;
    let target = to.primitive_class()?.name;
    l.u.decl(class, &format!("to{target}")).ok()?.into_iter().next()
}

/// Whether erasure makes cast `t` a `ClassCastException` that drops its operand: a cast between
/// primitive types without a conversion, as `true.asInstanceOf[Int]`, or of `Unit` to one; or a
/// cast of a `Unit` literal, value or `this` to a reference type `BoxedUnit` does not conform to,
/// which casts `BoxedUnit.UNIT` instead (dotty's `box` of a pure tree).
pub fn drops_operand(l: &mut Lower, t: TNodeId) -> bool {
    let Tree::TypeApply { fun, args } = *l.tpd.tree(t) else { return false };
    let cast = l.tpd.sym(fun).is_some_and(|s| s == l.defs.as_instance_of || s == l.defs.type_cast);
    let (Tree::Select { qualifier, .. }, true) = (l.tpd.tree(fun), cast) else { return false };
    let (expr, tpt) = (*qualifier, l.tpd.items(args)[0]);
    let target = l.tpd.tpe(tpt);
    let widened = l.u.widen(l.tpd.tpe(expr));
    let widened_target = l.u.widen(target);
    if l.u.value_class(widened_target).is_some() || l.u.value_class(widened).is_some() {
        return false;
    }
    match (l.u.erase(widened), l.u.erase(target)) {
        (a, b) if a.is_primitive() && b.is_primitive() => a != b && conversion(l, &a, &b).is_none(),
        (Erased::Unit, b) if b.is_primitive() => true,
        (Erased::Unit, b) => {
            let pure =
                matches!(l.tpd.tree(expr), Tree::Literal { .. } | Tree::Ident { .. } | Tree::This { .. });
            pure && is_boxed_target(&b) && !conforms(l, &Erased::boxed_unit(), &b)
        }
        _ => false,
    }
}

/// `throw new ClassCastException()` at `expr`, which it drops, with dotty's warning that the
/// conversion from type `from` to primitive `to` fails (dotty's `primitiveConversion` without a
/// `toX` method).
pub fn failed_conversion(l: &mut Lower, expr: TNodeId, from: &str, to: &Erased) -> TNodeId {
    let to = to.primitive_class().map_or("", |p| p.name);
    l.warnings.warning_unpositioned(format!("conversion from {from} to {to} will always fail at runtime."));
    l.warnings.items.last_mut().into_iter().for_each(|d| d.phase = Phase::Erasure);
    let throw = class_cast_exception(l, None);
    let span = l.tpd.span(expr);
    l.with_span(throw, span)
}

/// `throw new ClassCastException(message)`, or without an argument.
pub fn class_cast_exception(l: &mut Lower, message: Option<&str>) -> TNodeId {
    let class = l.u.class_ref("java.lang.ClassCastException");
    let class = l.u.class_symbol(class).expect("`ClassCastException`");
    let string = l.u.class_ref(tasty::defn::STRING);
    let string = l.u.class_symbol(string);
    let ctors = l.u.decls_named(class, names::nme::CONSTRUCTOR);
    let ctor = ctors.into_iter().find(|&c| {
        let info = l.u.info(c);
        match l.u.method(info).map(|m| m.params) {
            Some(&[(_, p)]) => message.is_some() && l.u.class_symbol(p) == string,
            Some([]) => message.is_none(),
            _ => false,
        }
    });
    let ctor = ctor.expect("a `ClassCastException` constructor");
    let new = l.new_(class, Span::NONE);
    let args: Vec<TNodeId> = message.into_iter().map(|m| l.string_literal(m)).collect();
    let error = l.call(new, ctor, &args);
    l.tpd.get_mut(error).tpe = l.tpd.get(new).tpe;
    l.throw_(error)
}
