// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/FirstTransform.scala
//! `FirstTransform`'s `foldCondition`: `true && y` is `y`, `false && y` is `false`, `true || y`
//! is `true`, `false || y` is `y`.

use crate::Lower;
use names::nme;
use syntax::ast::constant::Constant;
use typer::tpd::{TNodeId, Tree};

/// Replaces `t` by the operand it reduces to, if it is `&&` or `||` on a boolean literal; returns
/// whether that drops the second operand.
pub fn fold(l: &mut Lower, t: TNodeId) -> bool {
    let Tree::Apply { fun, args } = *l.tpd.tree(t) else { return false };
    let &[y] = l.tpd.items(args) else { return false };
    let Tree::Select { qualifier: x, .. } = *l.tpd.tree(fun) else { return false };
    let &Tree::Literal { value: Constant::Boolean(c) } = l.tpd.tree(x) else { return false };
    let and = match l.tpd.sym(fun) {
        Some(op) if op == l.defs.and => true,
        Some(op) if l.u.symbol(op).name == nme::ZOR && l.case_classes().is_ok_and(|c| c.or == op) => false,
        _ => return false,
    };
    l.copy_node(t, if c == and { y } else { x });
    c != and
}
