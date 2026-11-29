// A type a typed pattern binds against a selector with a wildcard argument: bounded as the GADT
// constraint bounds it, then avoided in the case's type.
class Box[T](x: T) { def get: T = x }

object Test {
  val xs = List(Some(Box[Integer](1)), Some(Box[Int](2)))
  val ys = xs.map { case Some(b: Box[_]) => b.get }
}
