// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeBodyBuilder.scala
// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenExpr.scala
//! The operands of a string concatenation `a + b + …` (dotty's and nscplugin's `liftStringConcat`
//! and `genStringConcat`).

use super::primitives::{Prim, scala_primitive};
use crate::Lower;
use names::nme;
use syntax::ast::constant::Constant;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

/// Whether `sym` is `String`'s `+`, or a primitive's `+` taking a `String`.
pub fn is_string_concat(l: &mut Lower, sym: SymbolId) -> bool {
    l.u.symbol(sym).name == nme::ADD && scala_primitive(l, sym) == Some(Prim::Concat)
}

/// The operands of the concatenations `t` is a chain of, from left to right.
pub fn lift_string_concat(l: &mut Lower, t: TNodeId) -> Vec<TNodeId> {
    if let Tree::Apply { fun, args } = *l.tpd.tree(t)
        && let Tree::Select { qualifier, .. } = *l.tpd.tree(fun)
        && let Some(s) = l.tpd.sym(fun)
        && is_string_concat(l, s)
    {
        let mut parts = lift_string_concat(l, qualifier);
        parts.extend(l.tpd.items(args));
        return parts;
    }
    vec![t]
}

/// The value `t` boxes if it is a call of a primitive's `box`, else `t`.
pub fn unboxed(l: &mut Lower, t: TNodeId) -> TNodeId {
    if let Tree::Apply { fun, args } = *l.tpd.tree(t)
        && l.tpd.sym(fun).is_some_and(|s| l.is_box(s))
        && let [value] = l.tpd.items(args)
    {
        return *value;
    }
    t
}

/// Whether `t` is the literal `""`.
pub fn is_empty_string(l: &Lower, t: TNodeId) -> bool {
    matches!(l.tpd.tree(t), Tree::Literal { value: Constant::String(s) } if s.is_empty())
}
