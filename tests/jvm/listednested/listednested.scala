import scala.compiletime.testing.typeCheckErrors
import scala.annotation.implicitNotFound
import scala.deriving.Mirror

class Derived[+A](val instance: A)
class Get[A]
object Get { given Get[Int] = new Get[Int] }

@implicitNotFound("Cannot find or construct ${A}")
class Read[A]
object Read extends Low {
  def apply[A](implicit r: Read[A]): Read[A] = r
  given tupleBase[H](using H: Read[H]): Read[H *: EmptyTuple] = new Read
  given tuple[H, T <: Tuple](using H: Read[H], T: Read[T]): Read[H *: T] = new Read
  given fromGet[A](using Get[A]): Read[A] = new Read
}
trait Low { given fromDerived[A](using ev: Derived[Read[A]]): Read[A] = ev.instance }

case class Plain(a: Int)

@main def test(): Unit =
  println(typeCheckErrors("Read[(Int, Plain)]").map(_.message.takeWhile(_ != '.')))
  println(typeCheckErrors("Read[(Int, Int)]").size)
