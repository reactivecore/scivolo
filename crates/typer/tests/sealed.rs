//! The children of sealed classes and the shape of generic products, of typed snippets.

mod snippet;

use snippet::{Snippet, typed};
use typer::sealed::{direct_children, enum_cases, is_contained_in, is_product_shape, param_lists};

fn names(s: &Snippet, symbols: &[tasty::SymbolId]) -> Vec<String> {
    symbols.iter().map(|&c| s.u.symbol(c).name.to_string()).collect()
}

#[test]
fn enum_cases_are_the_classes_and_values_in_definition_order() {
    let Some(mut s) = typed("enum E { case B; case A(n: Int); case C extends E; def f = 1 }") else { return };
    let e = s.symbol("E");
    let cases = enum_cases(&mut s.u, e);
    assert_eq!(names(&s, &cases), ["B", "A", "C"]);
}

#[test]
fn children_are_classes_and_object_values_with_the_class_as_parent_each_once() {
    let text = "sealed trait T; class X extends T; class Y extends X; case object Z extends T; class Other";
    let Some(mut s) = typed(text) else { return };
    let [t, x, y, other] = ["T", "X", "Y", "Other"].map(|n| s.symbol(n));
    let z_class = s.symbol("Z$");
    let classes = [(5, z_class), (1, x), (2, y), (3, t), (4, other), (6, x)];
    let children = direct_children(&mut s.u, t, &classes);
    assert_eq!(children[0], x);
    assert_eq!(names(&s, &children), ["X", "Z"]);
    assert!(!s.u.is_module_class(children[1]), "the object's value");
}

#[test]
fn generic_products_are_concrete_case_classes_of_one_parameter_list() {
    let text = "case class One(a: Int, b: Int); case class Two(a: Int)(b: Int); case class Poly[A](a: A)
abstract case class Abstract(a: Int); class Plain(a: Int)";
    let Some(mut s) = typed(text) else { return };
    let shapes =
        [("One", 1, true), ("Two", 2, false), ("Poly", 1, true), ("Abstract", 1, false), ("Plain", 1, false)];
    for (name, lists, product) in shapes {
        let c = s.symbol(name);
        assert_eq!(param_lists(&mut s.u, c), lists, "{name}");
        assert_eq!(is_product_shape(&mut s.u, c, false), product, "{name}");
        assert!(!is_product_shape(&mut s.u, c, true), "{name} as a value class");
    }
}

#[test]
fn a_symbol_is_contained_in_its_owners_and_itself() {
    let Some(s) = typed("class C { def m = { class L; new L } }; class D") else { return };
    let [c, l, d] = ["C", "L", "D"].map(|n| s.symbol(n));
    assert!(is_contained_in(&s.u, l, c) && is_contained_in(&s.u, l, l));
    assert!(!is_contained_in(&s.u, c, l) && !is_contained_in(&s.u, l, d));
}
