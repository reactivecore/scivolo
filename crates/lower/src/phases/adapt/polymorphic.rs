// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//   compiler/src/dotty/tools/dotc/transform/Erasure.scala
//! Calls whose erased signature is not their method's: the operations of arrays of a known
//! element type and `synchronized`.

use crate::{Lower, Result, unsupported};
use names::nme;
use tasty::Erased;
use typer::tpd::{TNodeId, Tree};

/// The erased parameters and result of array operation `fun`, a selection of `apply`, `update`
/// or `length` on an array of a known element type; `None` for another function.
pub fn array_op(l: &mut Lower, fun: TNodeId) -> Option<(Vec<Erased>, Erased)> {
    let Tree::Select { qualifier, .. } = *l.tpd.tree(fun) else { return None };
    let m = l.tpd.sym(fun)?;
    let owner = l.u.symbol(m).owner?;
    if !l.is_known(owner, crate::definitions::Known::Array) {
        return None;
    }
    let array = l.u.widen(l.tpd.tpe(qualifier));
    let Erased::Array(elem) = l.u.erase(array) else { return None };
    let int = Erased::Prim(&tasty::defn::PrimitiveClass::INT);
    match l.u.symbol(m).name.as_str() {
        nme::APPLY => Some((vec![int], *elem)),
        nme::UPDATE => Some((vec![int, *elem], Erased::Unit)),
        nme::LENGTH => Some((Vec::new(), int)),
        _ => None,
    }
}

/// Whether `fun` applies `synchronized` to a type, which stays polymorphic after erasure
/// (dotty's `isPolymorphicAfterErasure`).
pub fn is_synchronized(l: &Lower, fun: TNodeId) -> bool {
    matches!(*l.tpd.tree(fun),
        Tree::TypeApply { fun: sel, .. } if l.tpd.sym(sel) == Some(l.defs.synchronized))
}

/// The erased type argument of `synchronized` application `fun`, a value class as itself and
/// `BoxedUnit` for `Unit`; `None` for another function.
pub fn synchronized_type(l: &mut Lower, fun: TNodeId) -> Option<Erased> {
    let Tree::TypeApply { args, .. } = *l.tpd.tree(fun) else { return None };
    let &[targ] = l.tpd.items(args) else { return None };
    is_synchronized(l, fun).then(|| l.u.erase_boxed(l.tpd.tpe(targ)).boxing_unit())
}

/// Makes identifier `sel` of `synchronized` its selection on the qualifier it leaves implicit.
pub fn qualify_synchronized(l: &mut Lower, sel: TNodeId) -> Result<()> {
    let span = l.tpd.span(sel);
    match crate::phases::ident_prefix::qualify(l, sel, span) {
        true => Ok(()),
        false => unsupported(span, "`synchronized` on a prefix other than `this` or an object"),
    }
}
