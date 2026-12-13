// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/TypeTestsCasts.scala
//! `x.asInstanceOf[T]` as dotty's `transformAsInstanceOf` erases it.

use super::primitive_conversion::{class_cast_exception, failed_conversion, primitive_conversion};
use crate::definitions::type_ref;
use crate::phases::adapt::{adapt, converted, erased_type};
use crate::phases::casts::{class_named, conforms, conforms_to_class_file, type_of};
use crate::phases::mixin::is_jdk;
use crate::{Lower, Result, unsupported};
use syntax::ast::Span;
use tasty::{Erased, SymbolId, TypeId};
use typer::tpd::{Mark, TNodeId, Tree};

/// Cast `t` of `expr` to `target`: an ascription if `expr`'s type erases to `target`'s primitive
/// or lowered `expr` already is one, as the GADT cast of `{ t.asInstanceOf[t.type & Int] }`,
/// `expr` then `()` for `Unit` and a source cast of a value other than `Unit` to `BoxedUnit`, a
/// conversion (else a `ClassCastException`) or a cast of the boxed value from a primitive or `Unit`,
/// unboxing from a reference or `null` to a primitive, a `ClassCastException` for `Nothing`,
/// an ascription if `expr`'s erasure conforms to `target`'s (of a cast at `expr` if only its self
/// type's does), else `t`; casts from or to value classes as `value_cast`.
pub fn cast(l: &mut Lower, t: TNodeId, expr: TNodeId, tpt: TNodeId) -> Result<TNodeId> {
    let target = l.tpd.tpe(tpt);
    let to = l.u.erase(target);
    let widened = l.u.widen(l.tpd.tpe(expr));
    let found = l.u.erase(widened);
    let from = erased_type(l, expr);
    let span = l.tpd.span(t);
    let widened_target = l.u.widen(target);
    if l.u.value_class(widened_target).is_some() || l.u.value_class(widened).is_some() {
        return value_cast(l, t, expr, tpt);
    }
    if l.u.erase_boxed(target) != to || l.u.erase_boxed(widened) != found {
        return unsupported(span, "casts to or from value classes");
    }
    let refused = || unsupported(span, "casts between primitive values or to references");
    let erased_expr = this_class(l, expr).unwrap_or_else(|| found.clone());
    let upcast = conforms_to_class_file(l, &erased_expr, &to)
        && !to_raw_generic(l, &erased_expr, &to)
        && !universal_to_object(l, &erased_expr, &to);
    let made = l.tpd.has_mark(t, Mark::ExplicitCast);
    if !upcast && conforms(l, &erased_expr, &to) {
        l.tpd.mark(t, Mark::ExplicitCast);
    }
    let ascription = found.is_primitive() && found == to
        || (matches!(found, Erased::Null | Erased::Unit) && to == Erased::Unit);
    Ok(match (&found, &to) {
        _ if ascription => l.tpd.node(Tree::Typed { expr, tpt }, Span::NONE, Some(target), None),
        (Erased::Null, b) if b.is_primitive() => match l.erased_primitive(b) {
            Some(p) => converted(l, expr, p.module, p.unbox_method),
            None => return refused(),
        },
        (found, Erased::Unit) if *found != Erased::Unit => unit_after(l, expr),
        (f, Erased::Class(c))
            if c == "scala.runtime.BoxedUnit" && *f != Erased::Unit && !upcast && !span.is_synthetic() =>
        {
            unit_after(l, expr)
        }
        (a, b) if a.is_primitive() && b.is_primitive() => match primitive_conversion(l, expr, a, b) {
            Some(converted) => converted,
            None => {
                let from = l.u.show_user(widened);
                failed_conversion(l, expr, &from, b)
            }
        },
        (Erased::Unit, b) if b.is_primitive() => {
            let from = l.u.show_user(widened);
            failed_conversion(l, expr, &from, b)
        }
        (a, b) if a.is_primitive() && is_boxed_target(b) => match boxed_cast(l, t, expr, a) {
            Some(t) => t,
            None => return refused(),
        },
        (Erased::Unit, b) if is_boxed_target(b) => {
            let boxed_unit = Erased::boxed_unit();
            match conforms(l, &boxed_unit, &to) {
                true => {
                    let boxed = adapt(l, expr, &boxed_unit);
                    l.tpd.node(Tree::Typed { expr: boxed, tpt }, span, Some(target), None)
                }
                false => {
                    let boxed = crate::phases::adapt::boxed_unit(l, expr);
                    recast(l, t, expr, boxed)
                }
            }
        }
        (a, _) if a.is_primitive() => return refused(),
        (Erased::Unit, _) | (_, Erased::Unit) => return refused(),
        (_, b)
            if b.is_primitive() && matches!(from, Erased::Class(_) | Erased::Array(_) | Erased::Nothing) =>
        {
            adapt(l, expr, &to)
        }
        (_, b) if b.is_primitive() && from == to => {
            l.tpd.node(Tree::Typed { expr, tpt }, Span::NONE, Some(target), None)
        }
        (_, b) if b.is_primitive() => return refused(),
        (_, Erased::Nothing) if matches!(from, Erased::Class(_) | Erased::Array(_) | Erased::Null) => {
            throw_class_cast(l, expr)
        }
        _ if upcast => l.tpd.node(Tree::Typed { expr, tpt }, span, Some(target), None),
        _ if !made
            && !span.is_synthetic()
            && erased_expr != found
            && conforms_to_class_file(l, &found, &to) =>
        {
            let expr = crate::phases::casts::cast(l, expr, &to);
            l.tpd.mark(expr, Mark::ExplicitCast);
            l.tpd.node(Tree::Typed { expr, tpt }, span, Some(target), None)
        }
        _ => t,
    })
}

/// Whether erased class `from` is no subtype of `to`, another class with type parameters not
/// from the JDK, as dotty compares the raw reference to `from` with `to` applied: unless `from`
/// has as many type parameters, passed to `to` in order, each bounding `to`'s parameter's bounds
/// (dotty's `EtaExpansion`).
fn to_raw_generic(l: &mut Lower, from: &Erased, to: &Erased) -> bool {
    let (Erased::Class(f), Erased::Class(t)) = (from, to) else { return false };
    let (Some(f), Some(t)) = (class_named(l, f), class_named(l, t)) else { return false };
    let (fs, ts) = (l.u.type_params(f), l.u.type_params(t));
    if f == t || ts.is_empty() || is_jdk(l, t) {
        return false;
    }
    if fs.len() != ts.len() {
        return true;
    }
    let args: Vec<TypeId> = fs.iter().map(|&p| type_ref(l.u, p)).collect();
    let class = type_ref(l.u, f);
    let applied = l.u.intern_applied(class, &args);
    let Some(base) = l.u.base_type(applied, t) else { return true };
    let Some((_, found)) = l.u.applied(base) else { return true };
    let found = found.iter().map(|&a| l.u.annotated(a).map_or(a, |(a, _)| a));
    !found.eq(args) || !fs.iter().zip(&ts).all(|(&a, &b)| weaker_bounds(l, (base, t, b), a))
}

/// Whether the bounds of type parameter `p` of class `class`, as seen from `prefix`, lie within
/// those of type parameter `q`.
fn weaker_bounds(l: &mut Lower, (prefix, class, p): (TypeId, SymbolId, SymbolId), q: SymbolId) -> bool {
    let bounds = |l: &mut Lower, s| {
        let info = l.u.info(s);
        l.u.bounds(info).unwrap_or((info, info))
    };
    let (p_lo, p_hi) = bounds(l, p);
    let (p_lo, p_hi) = (l.u.as_seen_from(p_lo, prefix, class), l.u.as_seen_from(p_hi, prefix, class));
    let (q_lo, q_hi) = bounds(l, q);
    l.u.is_subtype(p_hi, q_hi) && l.u.is_subtype(q_lo, p_lo)
}

/// Whether `from` is a universal trait (one not deriving from `AnyRef`) and `to` is `Object`.
fn universal_to_object(l: &mut Lower, from: &Erased, to: &Erased) -> bool {
    let (Erased::Class(f), Erased::Class(t)) = (from, to) else { return false };
    let Some(f) = class_named(l, f).filter(|_| t == "java.lang.Object") else { return false };
    let object = l.u.defn().object;
    l.u.is_trait(f) && !l.u.derives_from(f, object)
}

/// The erasure of class `C` if `expr` is `C.this`, whatever its self type.
fn this_class(l: &mut Lower, expr: TNodeId) -> Option<Erased> {
    let (Tree::This { .. }, Some(c)) = (l.tpd.tree(expr), l.tpd.sym(expr)) else { return None };
    let tpe = type_ref(l.u, c);
    Some(l.u.erase(tpe))
}

/// Cast `t` of `expr` to `tpt` where either is a value class: an ascription to the boxed class
/// if the `innermost` expression's class derives from `tpt`'s, the boxed primitive cast, the
/// boxed value unboxed to a primitive, `expr` for `adapt` to unbox if `tpt` is a value class,
/// else `t` on the boxed value.
fn value_cast(l: &mut Lower, t: TNodeId, expr: TNodeId, tpt: TNodeId) -> Result<TNodeId> {
    let target = l.u.widen(l.tpd.tpe(tpt));
    let found = l.tpd.tpe(innermost(l, expr));
    let widened = l.u.widen(found);
    let (test, found) = (l.u.erase_boxed(target), l.u.erase_boxed(widened));
    let span = l.tpd.span(t);
    let derives = match (&found, &test) {
        (Erased::Class(f), Erased::Class(t)) => match (class_named(l, f), class_named(l, t)) {
            (Some(f), Some(t)) => l.u.derives_from(f, t),
            _ => false,
        },
        _ => false,
    };
    if derives {
        let tpe = type_of(l, &test);
        let tpt = l.type_tree(tpe, Span::NONE);
        return Ok(l.tpd.node(Tree::Typed { expr, tpt }, Span::NONE, Some(tpe), None));
    }
    let to_value = l.u.value_class(target).is_some();
    Ok(match (&found, &test) {
        (_, Erased::Unit) => return unsupported(span, "casts of value class values to Unit"),
        (a, _) if to_value && a.is_primitive() => match boxed_cast(l, t, expr, a) {
            Some(t) => t,
            None => return unsupported(span, "casts of primitive values to value classes"),
        },
        (_, b) if b.is_primitive() => {
            let object = Erased::object();
            let boxed = adapt(l, expr, &object);
            let object = crate::phases::casts::cast(l, boxed, &object);
            l.tpd.mark(object, Mark::ExplicitCast);
            adapt(l, object, &test)
        }
        (Erased::Class(_), _) if to_value && l.u.value_class(widened).is_some() => {
            return unsupported(span, "casts between value classes");
        }
        _ if to_value => expr,
        _ => {
            l.tpd.mark(t, Mark::ExplicitCast);
            t
        }
    })
}

/// Finds the expression that gives `t` its type once dotty retypes blocks after the typer: the
/// innermost result of nested blocks, as the GADT cast `{ t.asInstanceOf[t.type & C] }` typed `t.type`.
fn innermost(l: &Lower, mut t: TNodeId) -> TNodeId {
    while let Tree::Block { expr, .. } = *l.tpd.tree(t) {
        t = expr;
    }
    t
}

/// Whether a primitive or `Unit` value cast to erased type `to` is boxed and the box cast: `to` is
/// a class, an array, `Null` or `Nothing`.
pub fn is_boxed_target(to: &Erased) -> bool {
    matches!(to, Erased::Class(_) | Erased::Array(_) | Erased::Null | Erased::Nothing)
}

/// `{ expr; () }` at `expr`'s span.
fn unit_after(l: &mut Lower, expr: TNodeId) -> TNodeId {
    let span = l.tpd.span(expr);
    let unit = l.unit_literal(Span::NONE);
    let block = l.block(&[expr], unit, Span::NONE);
    let block = l.positioned(block);
    l.with_span(block, span)
}

/// Cast `t` of `expr` of erased primitive type `e` made a cast of `expr` boxed.
fn boxed_cast(l: &mut Lower, t: TNodeId, expr: TNodeId, e: &Erased) -> Option<TNodeId> {
    let p = l.erased_primitive(e)?;
    let boxed = converted(l, expr, p.module, p.box_method);
    Some(recast(l, t, expr, boxed))
}

/// Cast `t` of `expr` made a cast of `boxed`, `expr` boxed.
fn recast(l: &mut Lower, t: TNodeId, expr: TNodeId, boxed: TNodeId) -> TNodeId {
    let Tree::TypeApply { fun, .. } = *l.tpd.tree(t) else { unreachable!("a type application") };
    let Tree::Select { name, .. } = *l.tpd.tree(fun) else { unreachable!("a selection") };
    l.tpd.get_mut(fun).tree = Tree::Select { qualifier: boxed, name };
    l.tpd.get_mut(fun).span = l.tpd.span(expr);
    l.tpd.mark(t, Mark::ExplicitCast);
    t
}

/// `{ expr; throw new ClassCastException("Cannot cast to scala.Nothing") }`, at `expr` as erasure
/// sees it.
fn throw_class_cast(l: &mut Lower, expr: TNodeId) -> TNodeId {
    let throw = class_cast_exception(l, Some("Cannot cast to scala.Nothing"));
    let span = crate::phases::drop_inlined::span_before_erasure(l, expr);
    l.with_span(throw, span.end_pos().to_synthetic());
    let block = l.block(&[expr], throw, Span::NONE);
    l.with_span(block, span)
}
