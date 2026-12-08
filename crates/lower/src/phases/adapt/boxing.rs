// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Erasure.scala
//! Boxing an unboxed box as the box itself (dotty's `safelyRemovableUnboxArg`).

use crate::Lower;
use tasty::defn::PrimitiveClass;
use typer::tpd::{TNodeId, Tree};

/// The argument of `t` if `t` unboxes a value whose class is a box class.
pub fn removable_unbox_arg(l: &mut Lower, t: TNodeId) -> Option<TNodeId> {
    let Tree::Apply { fun, args } = *l.tpd.tree(t) else { return None };
    l.unboxed_by(l.tpd.sym(fun)?)?;
    let &[arg] = l.tpd.items(args) else { return None };
    let widened = l.u.widen(l.tpd.tpe(arg));
    let name = l.u.class_symbol(widened).map(|c| l.u.full_name(c))?;
    let boxed = PrimitiveClass::of_boxed(&name).is_some();
    (boxed || name == tasty::defn::BOXED_UNIT).then_some(arg)
}
