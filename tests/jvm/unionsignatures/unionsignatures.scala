// The parameter classes of methods taking unions of opaque types, as another run calls them.

trait P
class Q extends P
class R extends P

object O {
  opaque type T = String
  opaque type U = Integer
  opaque type Both = Q & Serializable
  opaque type F[X] = List[X]
  opaque type S[X] = Set[X]
}
import O.*

class C {
  def a(x: T | Integer): Int = 1
  def b(x: T | U): Int = 1
  def c(x: Both | R): Int = 1
  def d(x: F[Int] | S[Int]): Int = 1
  def e[X <: T, Y <: U](x: X | Y): Int = 1
  def f(x: Null | T | U): Int = 1
  def g(x: Array[T | U]): Int = 1
}

@main def unionsignatures(): Unit =
  for m <- classOf[C].getDeclaredMethods.sortBy(_.getName) do
    println(s"${m.getName}: ${m.getParameterTypes.head.getSimpleName}")
