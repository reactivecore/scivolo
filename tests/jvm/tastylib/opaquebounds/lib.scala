// Opaque types another run sees by their bounds only, and inline methods of an object beside one.

trait Wrappers[F[_], A] {
  opaque type Wrapped[X] <: F[X] = F[X]
  opaque type Pair <: (A, F[A]) = (A, F[A])
  def wrap[X](a: F[X]): Wrapped[X] = a
  def pair(a: A, b: F[A]): Pair = (a, b)
}
object lists extends Wrappers[List, Int]

object Shapes {
  opaque type Named <: (a: Int, b: String) = (a: Int, b: String)
  opaque type Full <: Option[Int] = Some[Int]
  def named: Named = (a = 2, b = "x")
  def full: Full = Some(3)

  opaque type Size = Int
  val base = 6
  object Inner {
    val width: Int = 7
    inline def size(x: Int): Size = { println(x + width); base }
    inline def twice(x: Int): Size = { size(x); size(x + 1) }
  }
}

class Unions { def of(x: Unions.T | Unions.U): String = "union" }
object Unions {
  opaque type T = String
  opaque type U = Integer
  def t: T = "t"
}
