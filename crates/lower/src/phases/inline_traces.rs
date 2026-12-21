// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inlines.scala
//! The calls of `Inlined` trees left as traces (dotty's `inlineCallTrace`, with the method called
//! in place of its top-level class).

use super::drop_for_map::marked_call;
use crate::Lower;
use typer::tpd::{TNodeId, Tree};

/// Replaces the call of each `Inlined` tree under `root`, such as `f(a)`, by a reference to the
/// method it calls, `f`. A call `drop_for_map` reads is left as it is.
pub fn transform(l: &mut Lower, root: TNodeId) {
    let mut todo = vec![root];
    while let Some(t) = todo.pop() {
        l.tpd.extend_traversed(t, &mut todo);
        let Tree::Inlined { call: Some(call), bindings, expansion } = *l.tpd.tree(t) else { continue };
        if marked_call(l, call) {
            continue;
        }
        let method = l.tpd.meth_part(call);
        let call = match *l.tpd.tree(method) {
            Tree::Select { name, .. } => {
                let node = l.tpd.get(method);
                let (tpe, sym) = (node.tpe, node.sym);
                l.tpd.node(Tree::Ident { name }, l.tpd.span(call), tpe, sym)
            }
            _ => method,
        };
        l.tpd.get_mut(t).tree = Tree::Inlined { call: Some(call), bindings, expansion };
    }
}
