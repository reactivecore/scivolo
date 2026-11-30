// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/transform/TypeTestsCasts.scala
//! Tests for singleton types: `expr.asInstanceOf[Object] eq s` for a reference `s`, `s == expr`
//! for a string constant or a value of another type (dotty's `tpd.isInstance`).

use crate::Lower;
use crate::phases::first_transform::literal;
use crate::phases::local_free::within;
use syntax::ast::Span;
use tasty::{Kind, SymbolId, Type, TypeId};
use typer::tpd::TNodeId;

/// `expr` tested for singleton type `tp`, already dealiased, whose value is `value` if given;
/// `None` if `tp` is no singleton.
pub fn is_instance(l: &mut Lower, expr: TNodeId, tp: TypeId, value: Option<TNodeId>) -> Option<TNodeId> {
    let value = match value {
        Some(v) => v,
        None => singleton(l, tp)?,
    };
    let object = l.u.class_ref(tasty::defn::OBJECT);
    let widened = l.u.widen(tp);
    if matches!(l.u.ty(tp), Type::Str(_)) || !l.u.is_subtype(widened, object) {
        return Some(l.equal(value, expr));
    }
    let expr = l.ensure_conforms(expr, object);
    Some(l.call(expr, l.defs.eq, &[value]))
}

/// Whether `tp` is the type of one value: a path or a constant.
pub fn is_singleton(l: &Lower, tp: TypeId) -> bool {
    match *l.u.ty(tp) {
        Type::TermRef(..) | Type::This(_) | Type::Constant(..) | Type::Str(_) => true,
        Type::Sym(_, s) => l.u.symbol(s).kind.is_term(),
        _ => false,
    }
}

/// Whether dealiased type `tp` is or has as a part of its union or intersection `this.type` of a
/// value class, whose value its extension methods take as a parameter.
pub fn has_value_class_this(l: &mut Lower, tp: TypeId) -> bool {
    match *l.u.ty(tp) {
        Type::Or(a, b, _) | Type::And(a, b) => {
            let (a, b) = (l.u.dealias(a), l.u.dealias(b));
            has_value_class_this(l, a) || has_value_class_this(l, b)
        }
        Type::This(c) => l.u.value_class(c).is_some(),
        _ => false,
    }
}

/// The value of singleton type `tp` without a span in the method `Erasure` types, if any: a
/// reference, `this` or a literal (dotty's `singleton`).
pub fn singleton(l: &mut Lower, tp: TypeId) -> Option<TNodeId> {
    singleton_in(l, tp, l.erasure_owner)
}

/// The value of singleton type `tp` without a span in `owner`, if known (dotty's `singleton`).
pub fn singleton_in(l: &mut Lower, tp: TypeId, owner: Option<SymbolId>) -> Option<TNodeId> {
    if !is_singleton(l, tp) {
        return None;
    }
    match *l.u.ty(tp) {
        Type::This(c) => {
            let c = l.u.class_symbol(c)?;
            Some(l.this(c, Span::NONE))
        }
        Type::Constant(..) | Type::Str(_) => {
            let lit = literal(l.u, tp)?;
            Some(l.tpd.node(lit, Span::NONE, Some(tp), None))
        }
        Type::Sym(prefix, s) => Some(reference(l, prefix, s, owner)),
        Type::TermRef(prefix, name) => {
            let s = l.u.resolve(prefix, name, false)?;
            Some(reference(l, Some(prefix), s, owner))
        }
        _ => None,
    }
}

/// A reference in `owner` to term `s` through `prefix` if that is a value (dotty's `ref`): an
/// object of a static owner without its `this`, `this` of an object selected on a `this` if
/// `owner` is in it.
fn reference(l: &mut Lower, prefix: Option<TypeId>, s: SymbolId, owner: Option<SymbolId>) -> TNodeId {
    let qualifier = match prefix.map(|p| (p, *l.u.ty(p))) {
        Some((p, Type::Sym(..) | Type::TermRef(..))) => singleton_in(l, p, owner),
        Some((p, Type::This(c))) => {
            let class = l.u.class_symbol(c);
            let package = class.is_some_and(|c| l.u.symbol(c).kind == Kind::Package);
            let static_owner = class.is_some_and(|c| l.u.is_static_owner(c));
            let elided = l.u.is_module(s) && static_owner;
            let module = l.u.is_module(s).then(|| l.u.module_class(s)).flatten();
            let inside = |l: &Lower, m| owner.is_some_and(|o| within(l, o, m));
            if let Some(m) = module.filter(|&m| !package && !elided && inside(l, m)) {
                return l.this(m, Span::NONE);
            }
            (!package && !elided).then(|| singleton_in(l, p, owner)).flatten()
        }
        _ => None,
    };
    match (qualifier, prefix) {
        (Some(q), _) => l.select(q, s, Span::NONE),
        (None, Some(p)) if l.u.is_module(s) && l.u.this_of(p).is_some() => {
            let id = l.ident(s, Span::NONE);
            l.tpd.get_mut(id).tpe = Some(l.u.intern_type(Type::Sym(Some(p), s)));
            id
        }
        (None, _) => l.ident(s, Span::NONE),
    }
}
