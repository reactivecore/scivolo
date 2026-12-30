import scala.annotation.implicitNotFound
import scala.compiletime.testing.*

@implicitNotFound("Nope ${A}")
trait Write[A]
@implicitNotFound("Two ${A} and ${B}.")
trait Two[A, B]
def w[A](using Write[A]) = 1
def t[A, B](using x: Two[A, B]) = 1

class Outer {
  class C
  type T
  case class F(i: Int)
  object O { class E }
  class Inner { class D; def errors = typeCheckErrors("w[D]") ++ typeCheckErrors("w[C]") }
  def errors = typeCheckErrors("w[C]") ++ typeCheckErrors("w[T]") ++ typeCheckErrors("w[(C, F)]") ++
    typeCheckErrors("w[O.E]") ++ typeCheckErrors("t[C, List[C]]") ++ typeCheckErrors("summon[Write[C => F]]")
}
class Sub extends Outer { def own = typeCheckErrors("w[C]") }
class Generic[X] { class H; def errors = typeCheckErrors("t[H, X]") }

/** `implicitNotFound` texts that name classes, types and type parameters of classes. */
object notfoundmembers {
  def main(args: Array[String]): Unit = {
    val o = new Outer
    val errors = o.errors ++ new o.Inner().errors ++ new Sub().own ++ new Generic[Int]().errors
    errors.foreach(e => println(e.message))
  }
}
