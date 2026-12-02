//! Walks over typed snippets: the owners they give, and the trees they visit.

mod snippet;

use snippet::{Snippet, typed};
use std::collections::HashSet;
use std::ops::ControlFlow;
use typer::tpd::{TNodeId, Tree, Walk, map_children, traverse, traverse_up};

const TEXT: &str = "package p
class C(val x: Int) extends Product1[Int] {
  def _1 = x
  def canEqual(that: Any) = { def same(o: C): Boolean = o.x == x; same(this) }
  val f = (y: Int) => { lazy val z = y + x; z }
  println({ val inner = 1; inner })
  object O { type T = Int; var v: T = 2 }
}
enum E { case A(n: Int); case B }
";

/// The owner a walk gives a definition is the owner of its symbol.
#[test]
fn definitions_are_walked_with_the_owners_of_their_symbols() {
    let Some(s) = typed(TEXT) else { return };
    let package = s.u.symbol(s.symbol("C")).owner.expect("the package");
    let Snippet { u, mut tpd, names, root } = s;
    let mut definitions = 0;
    traverse(&mut tpd, root, package, &mut |tpd, t, owner| {
        if let Tree::ValDef { name, .. } | Tree::DefDef { name, .. } | Tree::TypeDef { name, .. } =
            *tpd.tree(t)
            && let Some(s) = tpd.sym(t)
        {
            definitions += 1;
            assert_eq!(u.symbol(s).owner, Some(owner), "owner of {}", names.text(name.name));
        }
        Walk::Children
    });
    assert!(definitions > 20, "{definitions} definitions");
}

#[test]
fn walks_and_folds_visit_the_same_trees_each_once() {
    let Some(mut s) = typed(TEXT) else { return };
    let folded = s.trees();
    let (mut entered, mut left) = (Vec::new(), Vec::new());
    let start = s.u.root();
    traverse_up(
        &mut s.tpd,
        s.root,
        start,
        &mut |_, t, _| {
            entered.push(t);
            Walk::Children
        },
        &mut |_, t, _| {
            left.push(t);
            ControlFlow::Continue(())
        },
    );
    assert_eq!(entered, folded);
    let once: HashSet<TNodeId> = entered.iter().copied().collect();
    assert_eq!(once.len(), entered.len(), "a tree entered twice");
    assert_eq!(left.len(), entered.len());
    assert_eq!(left.into_iter().collect::<HashSet<_>>(), once);
}

#[test]
fn mapping_children_to_themselves_changes_no_tree() {
    let Some(mut s) = typed(TEXT) else { return };
    for t in s.trees() {
        assert!(!map_children(&mut s.tpd, t, &mut |_, c| c));
    }
}

#[test]
fn mapped_children_replace_the_tree_s_own() {
    let Some(mut s) = typed("object O { val a = 1; val b = 2 }") else { return };
    let (a, b) = (s.rhs("a"), s.rhs("b"));
    let def = s.def("a");
    assert!(map_children(&mut s.tpd, def, &mut |_, c| if c == a { b } else { c }));
    assert_eq!(s.rhs("a"), b);
}
