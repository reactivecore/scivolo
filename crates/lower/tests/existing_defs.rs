//! A synthetic member is not added where a class inherits a concrete one of the same signature
//! seen from the class, as `x: T` of a `Base[T]` member in a subclass of `Base[Int]` (#805),
//! and is added where an abstract override in a parent hides the concrete one.

mod snippet;

use snippet::lowered;

const SOURCE: &str = "trait Base[T] { def productElement(n: T): Any = \"B\"; def ordinal(x: T): Int = 9 }
case class C(a: Int) extends Base[Int]
sealed trait K
object K extends Base[K]
case class K1() extends K
abstract class A { override def toString: String = \"A\" }
abstract class Z extends A { override def toString: String }
case class Y(a: Int) extends Z";

/// Finds the definition in `dump` whose header starts with `header`, up to its closing brace.
fn def_text<'a>(dump: &'a str, header: &str) -> Option<&'a str> {
    let start = dump.find(header)?;
    let end = dump[start..].find("\n}").map_or(dump.len(), |e| start + e);
    Some(&dump[start..end])
}

#[test]
fn inherited_generic_members_are_kept() {
    let Some(case_class) = lowered(SOURCE, "C") else { return };
    let element = def_text(&case_class, "def @C::productElement(int)").expect("the bridge");
    assert!(element.contains("productElement(java.lang.Object)"), "{element}");
    let Some(companion) = lowered(SOURCE, "K$") else { return };
    assert!(companion.contains("def @K$::"), "{companion}");
    assert!(!companion.contains("def @K$::ordinal(K)"), "{companion}");
}

#[test]
fn members_an_abstract_override_hides_are_synthesized() {
    let Some(class) = lowered(SOURCE, "Y") else { return };
    assert!(class.contains("def @Y::toString"), "{class}");
}
