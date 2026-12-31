/** Extension methods of givens that cannot be accessed, passed over for the next ones (#1617). */
class A
object A {
  given x: AnyRef with { extension (a: A) private def go(i: Int): String = "private" }
  extension (a: A) def go(i: Int): String = "companion"
  def inside(a: A): String = a.go(1)
}

class Base { extension (b: B) protected def up: String = "protected" }
class B
object B {
  given base: Base = Base()
  extension (b: B) def up: String = "public"
}

@main def hiddenextensions(): Unit =
  println(A().go(3))
  println(A.inside(A()))
  println(B().up)
