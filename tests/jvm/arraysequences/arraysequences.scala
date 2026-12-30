/** Sequence arguments of types that derive from `Array`: intersections, bounded type parameters and
  * unions with `Null`; `null` itself. */
def sum(xs: Int*) = xs.sum
def all(xs: Any*) = xs.toList
def isNull(xs: String*) = xs == null

def left(a: Array[Int] & Matchable) = sum(a*)
def right(a: Matchable & Array[Int]) = sum(a*)
def generic[T](a: Array[T] & AnyRef) = all(a*)
def bounded[T <: Array[Int]](a: T) = sum(a*)
def nullable(a: (Array[String] & Matchable) | Null) = all(a*)
def formatted(a: Array[AnyRef] & Matchable) = String.format("%s-%s", a*)
def sequence(a: Seq[Int] & Matchable) = all(a*)

@main def arraysequences(): Unit = {
  println(left(Array(1, 2)))
  println(right(Array(1, 2)))
  println(generic(Array("s")))
  println(bounded(Array(3)))
  println(nullable(Array("a")))
  println(formatted(Array("a", "b")))
  println(sequence(List(1)))
  println(isNull(null*))
}
