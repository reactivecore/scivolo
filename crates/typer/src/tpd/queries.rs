// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//! Folds and searches of a typed tree and the trees under it, outer trees first and, but in
//! `traversed_subtrees`, children in the order of `Tpd::children`, the call of an `Inlined` tree
//! included.

use super::{TNodeId, Tpd};

impl Tpd {
    /// `f` folded over `t` and the trees under it (dotty's `DeepFolder`).
    pub fn fold<X>(&self, x: X, t: TNodeId, f: &mut dyn FnMut(X, TNodeId) -> X) -> X {
        let (mut x, mut todo) = (x, vec![t]);
        while let Some(t) = todo.pop() {
            x = f(x, t);
            let start = todo.len();
            self.extend_children(t, &mut todo);
            todo[start..].reverse();
        }
        x
    }

    /// Determines whether `t` or a tree under it satisfies `p` (dotty's `existsSubTree`).
    pub fn exists(&self, t: TNodeId, p: impl FnMut(TNodeId) -> bool) -> bool {
        self.find(t, p).is_some()
    }

    /// Finds the first tree, `t` or one under it, that satisfies `p` (dotty's `find`).
    pub fn find(&self, t: TNodeId, mut p: impl FnMut(TNodeId) -> bool) -> Option<TNodeId> {
        let mut todo = vec![t];
        while let Some(t) = todo.pop() {
            if p(t) {
                return Some(t);
            }
            let start = todo.len();
            self.extend_children(t, &mut todo);
            todo[start..].reverse();
        }
        None
    }

    /// Collects `t` and the trees under it (dotty's `filterSubTrees` of all trees).
    pub fn subtrees(&self, t: TNodeId) -> Vec<TNodeId> {
        self.fold(Vec::new(), t, &mut |mut out, t| {
            out.push(t);
            out
        })
    }

    /// Lists `t` and the trees under it breadth first, over the children `traversed` gives.
    pub fn traversed_subtrees(&self, t: TNodeId) -> Vec<TNodeId> {
        let mut out = vec![t];
        let mut i = 0;
        while i < out.len() {
            self.extend_traversed(out[i], &mut out);
            i += 1;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::Tree;
    use super::*;
    use syntax::ast::{Span, TName};
    use syntax::names::Names;

    /// `{ a; b }` with `a` an `Inlined` tree of call `c` and expansion `e`, in pre-order.
    fn unit() -> (Tpd, Vec<TNodeId>) {
        let name = TName { name: Names::default().intern("x"), is_type: false };
        let mut tpd = Tpd::default();
        let ident = |tpd: &mut Tpd| tpd.node(Tree::Ident { name }, Span::NONE, None, None);
        let (c, e) = (ident(&mut tpd), ident(&mut tpd));
        let bindings = tpd.list(&[]);
        let a = tpd.node(Tree::Inlined { call: Some(c), bindings, expansion: e }, Span::NONE, None, None);
        let b = ident(&mut tpd);
        let stats = tpd.list(&[a]);
        let block = tpd.node(Tree::Block { stats, expr: b }, Span::NONE, None, None);
        (tpd, vec![block, a, c, e, b])
    }

    #[test]
    fn collects_all_trees_outer_first_with_the_inlined_call() {
        let (tpd, order) = unit();
        assert_eq!(tpd.subtrees(order[0]), order);
    }

    #[test]
    fn traversed_subtrees_go_breadth_first_without_the_inlined_call() {
        let (tpd, order) = unit();
        let [block, a, _, e, b] = order[..] else { unreachable!() };
        assert_eq!(tpd.traversed_subtrees(block), [block, a, b, e]);
    }

    #[test]
    fn finds_the_first_match_and_stops() {
        let (tpd, order) = unit();
        let mut seen = Vec::new();
        let found = tpd.find(order[0], |t| {
            seen.push(t);
            matches!(tpd.tree(t), Tree::Ident { .. })
        });
        assert_eq!(found, Some(order[2]));
        assert_eq!(seen, order[..3]);
        assert!(tpd.exists(order[0], |t| t == order[4]));
        assert!(!tpd.exists(order[1], |t| t == order[4]));
    }
}
