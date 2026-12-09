import scala.deriving.Mirror

case class C[T](a: T)
object C { def fromProduct[U <: Product](p: U): String = "poly" }

@main def polyfromproduct(): Unit =
  println(summon[Mirror.ProductOf[C[Int]]].fromProduct(Tuple1(1)))
  println(C.fromProduct(Tuple1(2)))
