import scala.compiletime.testing.typeChecks

trait W[-A]
trait OW[-A] extends W[A]
object W:
  given W[Int] = new W[Int] {}
object OW:
  given mapW[V, M[A, B] <: collection.Map[A, B]](using W[V]): OW[M[String, V]] = new OW[M[String, V]] {}
  given productW[P <: Product]: OW[P] = new OW[P] {}

def f[T](t: T)(using OW[T]): Int = 1

object typechecksboundedparams:
  def main(args: Array[String]): Unit =
    println(typeChecks("f(1)"))
    println(typeChecks("f(Map(\"a\" -> 1))"))
    println(typeChecks("f(Some(1))"))
