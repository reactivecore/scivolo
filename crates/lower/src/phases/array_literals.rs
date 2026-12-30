// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ArrayApply.scala
//! The array part of dotty's `ArrayApply`: `Array(xs*)` with a class tag of a class literal, and
//! `Array(x, xs*)`, become array literals.

use super::array_apply::{applied, wrapped_literal};
use crate::Lower;
use crate::definitions::Known;
use names::{nme, tpnme};
use syntax::ast::Span;
use tasty::{Kind, Type};
use typer::tpd::{TNodeId, Tree};

/// The array literal for `Array.apply` or `IArray.apply` call `t`, if it applies one (dotty's
/// `isArrayModuleApply`).
pub fn array_literal(l: &mut Lower, t: TNodeId) -> Option<TNodeId> {
    let Tree::Apply { args, .. } = *l.tpd.tree(t) else { return None };
    let (m, _) = applied(l, t)?;
    let owner = l.u.symbol(m).owner?;
    let array = l.is_known(owner, Known::ArrayModuleClass)
        || l.is_known(owner, Known::IArrayModuleClass) && !l.u.symbol(m).is_extension();
    if l.u.symbol(m).name != nme::APPLY || !array {
        return None;
    }
    match *l.tpd.items(args) {
        [seq, tag] if is_class_tag_of_literal(l, tag) => {
            wrapped_literal(l, seq).filter(|&literal| !is_cast_to_primitives(l, seq, literal))
        }
        [first, seq] => {
            let literal = wrapped_literal(l, seq)?;
            let Tree::SeqLiteral { elems, elemtpt } = *l.tpd.tree(literal) else { return None };
            let all: Vec<TNodeId> =
                std::iter::once(first).chain(l.tpd.items(elems).iter().copied()).collect();
            let elems = l.tpd.list(&all);
            let tpe = l.tpd.tpe(literal);
            let all = l.tpd.node(Tree::SeqLiteral { elems, elemtpt }, Span::NONE, Some(tpe), None);
            Some(l.positioned(all))
        }
        _ => None,
    }
}

/// Whether wrapped array `literal` of `wrap`, a `wrapXArray` call of a primitive `X`, has elements
/// of another type than the primitive class (`Array[3](3)`), which dotty casts before wrapping
/// them and so does not take as an array literal.
fn is_cast_to_primitives(l: &mut Lower, wrap: TNodeId, literal: TNodeId) -> bool {
    let wrap = l.tpd.strip_typed(wrap);
    let Some(m) = l.tpd.sym(l.tpd.meth_part(wrap)) else { return false };
    if l.u.symbol(m).name == nme::WRAP_REF_ARRAY {
        return false;
    }
    let Tree::SeqLiteral { elemtpt, .. } = *l.tpd.tree(literal) else { return false };
    let elem = l.u.dealias(l.tpd.tpe(elemtpt));
    let class = matches!(l.u.ty(elem), Type::Sym(..) | Type::TypeRef(..))
        && l.u.referenced(elem).is_some_and(|s| l.u.symbol(s).kind == Kind::Class);
    !class
}

/// Whether `t` is `ClassTag.apply(classOf[C])`, its argument cast or not, or a `ClassTag` of a
/// primitive (dotty's `elideClassTag`).
fn is_class_tag_of_literal(l: &Lower, t: TNodeId) -> bool {
    let t = l.tpd.strip_typed(t);
    let Some(m) = l.tpd.sym(l.tpd.meth_part(t)) else { return false };
    let Some(owner) = l.u.symbol(m).owner else { return false };
    if !l.is_known(owner, Known::ClassTagModuleClass) {
        return false;
    }
    let name = l.u.symbol(m).name.as_str();
    if name != nme::APPLY {
        return [
            tpnme::BYTE,
            tpnme::SHORT,
            tpnme::CHAR,
            tpnme::INT,
            tpnme::LONG,
            tpnme::FLOAT,
            tpnme::DOUBLE,
            tpnme::BOOLEAN,
            tpnme::UNIT,
        ]
        .contains(&name);
    }
    let Tree::Apply { args, .. } = *l.tpd.tree(t) else { return false };
    let &[mut runtime_class] = l.tpd.items(args) else { return false };
    while let Tree::TypeApply { fun, .. } = *l.tpd.tree(runtime_class)
        && l.tpd.sym(fun) == Some(l.defs.as_instance_of)
        && let Tree::Select { qualifier, .. } = *l.tpd.tree(fun)
    {
        runtime_class = qualifier;
    }
    match *l.tpd.tree(runtime_class) {
        Tree::ClassLiteral { .. } => true,
        Tree::TypeApply { fun, .. } => l.tpd.sym(fun).is_some_and(|s| l.u.symbol(s).name == nme::CLASS_OF),
        Tree::Ident { .. } => l.tpd.sym(runtime_class).is_some_and(|s| l.u.symbol(s).name == nme::CLASS_OF),
        _ => false,
    }
}
