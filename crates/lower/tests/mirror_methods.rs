//! A companion object's method is kept as its mirror's `fromProduct` or `ordinal` only where the
//! typer counts it as that method: not a polymorphic one, nor one taking another instance of a
//! generic class, whose erased parameters match (#810).

mod snippet;

use snippet::lowered;

#[test]
fn polymorphic_from_product_is_not_the_mirrors() {
    let source = "case class C[T](a: T)
object C { def fromProduct[U <: Product](p: U): String = \"poly\" }";
    let Some(companion) = lowered(source, "C$") else { return };
    assert!(companion.contains("final def @C$::fromProduct(scala.Product): C :"), "{companion}");
    let to_poly = "method %2 <this> : @C$, fromProduct(scala.Product): java.lang.String";
    assert!(!companion.contains(to_poly), "no bridge to the polymorphic method: {companion}");
}

#[test]
fn ordinal_of_another_instance_is_not_the_mirrors() {
    let source = "sealed trait K[T]
object K { def ordinal(x: K[Int]): String = \"gi\" }
case class K1() extends K[Int]";
    let Some(companion) = lowered(source, "K$") else { return };
    assert!(companion.contains("final def @K$::ordinal(K): int :"), "{companion}");
}
