// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/quoted/QuotePatterns.scala
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//! The tuples of the patterns and types a quote pattern's extractor matches.

use super::{poly_call, runtime};
use crate::Lower;
use crate::definitions::type_ref;
use names::nme;
use syntax::ast::Span;
use tasty::{SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// The pattern of a tuple of `patterns` of types `types`: `EmptyTuple`, `TupleN.unapply`, or
/// `TupleXXL.unapplySeq` typed as a `TupleXXL` above 22.
pub fn tuple_pattern(l: &mut Lower, patterns: &[TNodeId], types: &[TypeId]) -> TNodeId {
    if patterns.is_empty() {
        let module = empty_tuple(l);
        return l.ident(module, Span::NONE);
    }
    let xxl = patterns.len() > tasty::defn::MAX_TUPLE_ARITY;
    let fun = match xxl {
        true => runtime(l, &tasty::module_class_name(tasty::defn::TUPLE_XXL), nme::UNAPPLY_SEQ, Span::NONE),
        false => {
            let tuple = tasty::module_class_name(&format!("{}{}", tasty::defn::TUPLE, patterns.len()));
            let unapply = runtime(l, &tuple, nme::UNAPPLY, Span::NONE);
            poly_call(l, unapply, types, Span::NONE)
        }
    };
    let fun = l.positioned(fun);
    let tpe = tuple_type(l, types);
    let (implicits, patterns) = (l.tpd.list(&[]), l.tpd.list(patterns));
    let unapply = l.tpd.node(Tree::UnApply { fun, implicits, patterns }, Span::NONE, Some(tpe), None);
    let unapply = l.positioned(unapply);
    if !xxl {
        return unapply;
    }
    let class = l.u.class_ref(tasty::defn::TUPLE_XXL);
    let tpt = l.type_tree(class, Span::NONE);
    let typed = l.tpd.node(Tree::Typed { expr: unapply, tpt }, Span::NONE, Some(class), None);
    l.positioned(typed)
}

/// `(T1, ..., Tn)`, `EmptyTuple` for no types, `T1 *: ... *: EmptyTuple` above 22.
pub fn tuple_type(l: &mut Lower, types: &[TypeId]) -> TypeId {
    if types.is_empty() || types.len() > tasty::defn::MAX_TUPLE_ARITY {
        let module = empty_tuple(l);
        let empty = type_ref(l.u, module);
        let pair = l.u.class_ref(tasty::defn::PAIR);
        return types.iter().rev().fold(empty, |rest, &t| l.u.intern_applied(pair, &[t, rest]));
    }
    let class = l.u.class_ref(&format!("scala.Tuple{}", types.len()));
    l.u.intern_applied(class, types)
}

/// Object `scala.EmptyTuple`.
fn empty_tuple(l: &mut Lower) -> SymbolId {
    let class = l.u.class_ref("scala.EmptyTuple$");
    l.u.class_symbol(class).and_then(|c| l.u.source_module(c)).expect("EmptyTuple")
}
