//! The attachments a copy of a tree keeps.

use syntax::ast::Span;
use syntax::ast::constant::Constant;
use tasty::TypeId;
use typer::tpd::{Mark, Tpd, Tree};

/// A literal `()` at offset 3 of type `tpe`.
fn unit_literal(tpd: &mut Tpd, tpe: TypeId) -> typer::tpd::TNodeId {
    tpd.node(Tree::Literal { value: Constant::Unit }, Span::new(3, 5, 3), Some(tpe), None)
}

/// `copy_node` keeps every sticky mark, and only those.
#[test]
fn a_copy_keeps_the_sticky_marks() {
    let mut tpd = Tpd::default();
    let t = unit_literal(&mut tpd, TypeId(1));
    let plain = [Mark::FreshType, Mark::InternalAnnotation, Mark::UnboxedType, Mark::ByNameClosure];
    for mark in Mark::STICKY.into_iter().chain(plain) {
        tpd.mark(t, mark);
    }

    let copy = tpd.copy_node(t, tpd.tree(t).clone(), Some(TypeId(1)), None);

    for mark in Mark::STICKY.into_iter().chain(plain) {
        assert_eq!(tpd.has_mark(copy, mark), !plain.contains(&mark), "{mark:?} on the copy");
        assert!(tpd.has_mark(t, mark), "{mark:?} on the original");
    }
    assert_eq!(tpd.span(copy), tpd.span(t));
}

/// `copy_node` keeps the inlined span, and the path type if the copy has the tree's type.
#[test]
fn a_copy_keeps_the_inlined_span_and_the_path_type_of_its_type() {
    let mut tpd = Tpd::default();
    let t = unit_literal(&mut tpd, TypeId(1));
    let call = Span::new(10, 20, 10).as_inlined_call();
    tpd.set_inlined_span(t, call);
    tpd.set_path_type(t, TypeId(2));

    let same = tpd.copy_node(t, tpd.tree(t).clone(), Some(TypeId(1)), None);
    let retyped = tpd.copy_node(t, tpd.tree(t).clone(), Some(TypeId(3)), None);

    assert_eq!(tpd.inlined_span(same), Some(call));
    assert_eq!(tpd.inlined_span(retyped), Some(call));
    assert_eq!(tpd.path_type(same), Some(TypeId(2)));
    assert_eq!(tpd.path_type(retyped), None);
}

/// A copy of a tree without attachments has none.
#[test]
fn a_copy_of_an_unmarked_tree_has_no_attachments() {
    let mut tpd = Tpd::default();
    let t = unit_literal(&mut tpd, TypeId(1));

    let copy = tpd.copy_node(t, tpd.tree(t).clone(), Some(TypeId(1)), None);

    assert!(Mark::STICKY.iter().all(|&m| !tpd.has_mark(copy, m)));
    assert_eq!((tpd.inlined_span(copy), tpd.path_type(copy)), (None, None));
}
