// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Erasure.scala
//   compiler/src/dotty/tools/dotc/transform/InterceptedMethods.scala
//! Erasure's adaptation of a typed tree to its expected erased type: parameterless methods
//! applied, values boxed, unboxed or cast.

mod boxing;
mod polymorphic;
mod units;
mod value;

pub use polymorphic::{array_op, is_synchronized, qualify_synchronized, synchronized_type};
pub use units::{ascription_type, boxed_unit, is_pure_unit, unboxed_ascribed};

use super::casts::{cast, class_named, conforms, is_cast, is_new_array};
use super::select_static::is_static_enum_value;
use super::type_tests::primitive_conversion::{failed_conversion, primitive_conversion};
use crate::Lower;
use crate::definitions::Known;
use crate::symbols::{has, is_java_field, is_java_static};
use names::{nme, tpnme};
use syntax::ast::Span;
use tasty::tags::{FIELDaccessor, OBJECT};
use tasty::{Erased, Kind, SymbolId};
use typer::tpd::{Mark, TNodeId, Tree};

/// Whether `t` refers to a method without parameter lists: a getter, a value of a class other
/// than a field, or a parameterless `def`.
pub fn is_parameterless_ref(l: &mut Lower, t: TNodeId) -> bool {
    let (Tree::Select { .. } | Tree::Ident { .. }, Some(s)) = (l.tpd.tree(t), l.tpd.sym(t)) else {
        return false;
    };
    let in_class = l.u.symbol(s).owner.is_some_and(|o| l.u.is_class(o));
    let class_value = matches!(l.u.symbol(s).kind, Kind::Val | Kind::Param)
        && in_class
        && !l.u.is_module(s)
        && !l.fields.contains_key(&s)
        && !is_java_field(l.u, s)
        && !is_static_enum_value(l, s)
        && s != l.defs.boxed_unit_unit;
    let method = l.u.symbol(s).kind == Kind::Def || has(l.u, s, FIELDaccessor) || class_value;
    let mut info = l.u.info(s);
    while let Some(p) = l.u.poly(info) {
        info = p.result;
    }
    method && !l.u.is_constructor(s) && !is_class_of(l, s) && l.u.method(info).is_none()
}

/// Whether `s` is `Predef.classOf`, a constant rather than a call.
pub fn is_class_of(l: &Lower, s: tasty::SymbolId) -> bool {
    let sym = l.u.symbol(s);
    sym.name == nme::CLASS_OF && sym.owner.is_some_and(|o| l.is_known(o, Known::PredefClass))
}

/// The erased type of `t` as erasure leaves it: a call's erased result type, a value's erased
/// declared type, an ascription's or a cast's target's erasure, else the erasure of its type.
pub fn erased_type(l: &mut Lower, t: TNodeId) -> Erased {
    let sym = l.tpd.sym(t);
    match *l.tpd.tree(t) {
        Tree::Apply { fun, .. } => match (array_op(l, fun), synchronized_type(l, fun), l.tpd.sym(fun)) {
            (Some((_, result)), _, _) | (None, Some(result), _) => result,
            (None, None, Some(m)) if !l.u.is_constructor(m) => l.u.erased_method_value(m).1,
            (None, None, Some(_)) => l.u.erase_boxed(l.tpd.tpe(t)),
            _ => l.u.erase_value(l.tpd.tpe(t)),
        },
        Tree::TypeApply { args, .. } if is_cast(l, t) => {
            let target = l.tpd.tpe(l.tpd.items(args)[0]);
            l.u.erase_boxed(target)
        }
        Tree::New { .. } => l.u.erase_boxed(l.tpd.tpe(t)),
        Tree::This { .. } => match *l.u.ty(l.tpd.tpe(t)) {
            tasty::Type::This(class) => l.u.erase_boxed(class),
            _ => l.u.erase_boxed(l.tpd.tpe(t)),
        },
        Tree::Block { expr, .. } => erased_type(l, expr),
        Tree::If { .. } | Tree::Try { .. } if l.has_boxed_type(t) => l.u.erase_boxed(l.tpd.tpe(t)),
        Tree::Typed { tpt, .. } => ascription_type(l, tpt),
        Tree::Ident { .. } | Tree::Select { .. } if sym.is_some_and(|s| l.defs.is_boxed_unit(s)) => {
            Erased::boxed_unit()
        }
        Tree::Ident { .. } | Tree::Select { .. } => match sym {
            Some(s) if !l.u.is_module(s) && l.u.symbol(s).kind.is_term() => {
                let info = l.u.info(s);
                match l.u.erase_value(info) {
                    Erased::Unit if matches!(l.u.symbol(s).kind, Kind::Val | Kind::Param) => {
                        Erased::boxed_unit()
                    }
                    e => e,
                }
            }
            _ => l.u.erase_value(l.tpd.tpe(t)),
        },
        _ => l.u.erase_value(l.tpd.tpe(t)),
    }
}

/// `span` with its start as point, as a tree made without a span takes from its parts.
pub fn from_start(span: Span) -> Span {
    if span.exists() { span.with_point(span.start()) } else { span }
}

/// `t()`, of `t`'s result type, spanning `t` with its start as point, unless `t` refers to a Java
/// static, which stands for a JDK field, or is an intrinsic of a type, at its type application;
/// `x.##` spanning `x` (dotty's `poundPoundValue`).
pub fn applied_to_none(l: &mut Lower, t: TNodeId) -> TNodeId {
    let span = match (l.tpd.sym(t), l.tpd.tree(t)) {
        (Some(s), _) if is_java_static(l.u, s) => l.tpd.span(t),
        _ if l.non_erased.contains_key(&t) => l.non_erased[&t].1,
        (Some(s), &Tree::Select { qualifier, .. })
            if l.u.symbol(s).name == nme::HASHHASH && l.u.symbol(s).owner == Some(l.u.defn().any) =>
        {
            from_start(l.tpd.span(qualifier))
        }
        _ => from_start(l.tpd.span(t)),
    };
    let widened = l.u.widen(l.tpd.tpe(t));
    let tpe = l.u.method(widened).filter(|m| m.params.is_empty()).map_or(widened, |m| m.result);
    l.apply(t, &[], tpe, span)
}

/// `t` adapted to erased type `pt` (dotty's `Boxing.adaptToType`): boxed if a primitive value or
/// `()` where a reference is expected, the box then adapted in turn, unboxed if a reference where
/// a primitive is, cast if a reference of a class that does not conform.
pub fn adapt(l: &mut Lower, t: TNodeId, pt: &Erased) -> TNodeId {
    let from = erased_type(l, t);
    value::adapt_from(l, t, from, pt)
}

/// Adapts `t`, of erased type `from`, to `pt`, neither a value class that still has its wrapper
/// type: casts, boxes, unboxes or converts as `adapt` does.
pub fn adapt_plain(l: &mut Lower, t: TNodeId, from: &Erased, pt: &Erased) -> TNodeId {
    let reference = |e: &Erased| matches!(e, Erased::Class(_) | Erased::Array(_));
    if from.is_primitive()
        && reference(pt)
        && let Some(arg) = boxing::removable_unbox_arg(l, t)
    {
        return arg;
    }
    match (from, pt) {
        (from, pt) if from.is_primitive() && reference(pt) => match l.erased_primitive(from) {
            Some(p) => {
                let boxed = converted(l, t, p.module, p.box_method);
                adapt(l, boxed, pt)
            }
            None => t,
        },
        (Erased::Unit, pt) if reference(pt) => {
            let boxed = boxed_unit(l, t);
            adapt(l, boxed, pt)
        }
        (a, b) if a.is_primitive() && b.is_primitive() && a != b => match primitive_conversion(l, t, a, b) {
            Some(select) => applied_to_none(l, select),
            None => failed_conversion(l, t, a.primitive_class().map_or("", |p| p.name), b),
        },
        (Erased::Unit, to) if to.is_primitive() => failed_conversion(l, t, tpnme::UNIT, to),
        (Erased::Class(_) | Erased::Array(_), to) if to.is_primitive() => match l.erased_primitive(to) {
            Some(p) => converted(l, t, p.module, p.unbox_method),
            None => t,
        },
        (from, Erased::Unit) if reference(from) || from.is_primitive() || *from == Erased::Null => {
            units::discarded(l, t)
        }
        (from, to)
            if reference(from)
                && (reference(to) || matches!(to, Erased::Nothing | Erased::Null))
                && !conforms(l, from, to) =>
        {
            cast(l, t, to)
        }
        (Erased::Null, Erased::Array(_)) => cast(l, t, pt),
        (Erased::Null, Erased::Class(name))
            if class_named(l, name)
                .is_some_and(|c| l.u.symbol(c).flags.has(OBJECT) || l.u.underlying(c).is_some()) =>
        {
            let c = cast(l, t, pt);
            l.tpd.mark(c, Mark::NullCast);
            c
        }
        (Erased::Array(_), Erased::Array(_)) if from != pt && is_new_array(l, t) => {
            let c = cast(l, t, pt);
            l.tpd.mark(c, Mark::ExplicitCast);
            c
        }
        _ => t,
    }
}

/// `t: tpe`, of type `tpe`, at `span`.
pub fn ascribed(l: &mut Lower, t: TNodeId, tpe: tasty::TypeId, span: Span) -> TNodeId {
    let tpt = l.type_tree(tpe, Span::NONE);
    l.tpd.node(Tree::Typed { expr: t, tpt }, span, Some(tpe), None)
}

/// `C.m(t)` for object `C` with method `m`.
pub fn converted(l: &mut Lower, t: TNodeId, module: SymbolId, m: SymbolId) -> TNodeId {
    let span = from_start(l.tpd.span(t));
    let module_ref = l.ident(module, span);
    let fun = l.select(module_ref, m, span);
    let info = l.u.info(m);
    let result = l.u.result_type(info);
    l.apply(fun, &[t], result, span)
}
