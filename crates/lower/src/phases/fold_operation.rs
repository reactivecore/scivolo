// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ConstFold.scala
//! Operations on constants typed by their results (dotty's `ConstFold` in `constToLiteral`).

use super::first_transform::{constant, term_ref_underlying};
use crate::Lower;
use syntax::ast::constant::Constant;
use typer::tpd::{TNodeId, Tree};

/// Gives `t`, an operation on constants under type ascriptions, as `(2: Int) == 2` left of `two(1)
/// == 2` with `inline def two(x: Int): Int = x + x`, the constant type of its result, of which
/// `first_transform` makes a literal.
pub fn fold(l: &mut Lower, t: TNodeId) {
    let known = |l: &Lower, op: TNodeId| l.tpd.sym(op).is_some_and(|m| l.u.is_known_pure_op(m));
    let folded = match *l.tpd.tree(t) {
        Tree::Select { qualifier, name } if known(l, t) => {
            operand(l, qualifier).and_then(|x| typer::fold_unop(l.names.text(name.name), &x))
        }
        Tree::Apply { fun, args } if known(l, fun) => {
            let (&Tree::Select { qualifier, name }, &[arg]) = (l.tpd.tree(fun), l.tpd.items(args)) else {
                return;
            };
            match (operand(l, qualifier), operand(l, arg)) {
                (Some(x), Some(y)) => typer::fold_binop(l.names.text(name.name), &x, &y),
                _ => None,
            }
        }
        _ => None,
    };
    if let Some(c) = folded {
        l.tpd.get_mut(t).tpe = Some(typer::tpd::constant_type_of(l.u, &c));
    }
}

/// The constant `t` denotes, through type ascriptions (dotty's `ConstFold.ConstantTree`).
fn operand(l: &mut Lower, t: TNodeId) -> Option<Constant> {
    match *l.tpd.tree(t) {
        Tree::Typed { expr, .. } => operand(l, expr),
        Tree::Literal { value: Constant::Null } => Some(Constant::Null),
        _ => {
            let tpe = term_ref_underlying(l, l.tpd.get(t).tpe?);
            constant(l.u, tpe)
        }
    }
}
