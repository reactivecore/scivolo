import scala.compiletime.{erasedValue, summonAll}
import scala.deriving.Mirror

class Derived[+A](val instance: A)
class Write[A](val n: Int)
object Write extends Low {
  given Write[Int] = new Write(1)
  given Write[String] = new Write(1)
  given option[A](using w: Write[A]): Write[Option[A]] = new Write(w.n)

  trait Auto {
    implicit final inline def auto[A <: Product](using m: Mirror.ProductOf[A]): Derived[Write[A]] =
      Derived(impl[A])
  }
  inline def derived[A <: Product](using m: Mirror.ProductOf[A]): Write[A] = impl[A]
  private inline def impl[A <: Product](using m: Mirror.ProductOf[A]): Write[A] =
    inline erasedValue[m.MirroredElemTypes] match {
      case _: EmptyTuple => compiletime.error("empty")
      case _ =>
        val all: Tuple.Map[m.MirroredElemTypes, Write] = summonAll[Tuple.Map[m.MirroredElemTypes, Write]]
        new Write[A](all.productIterator.map(_.asInstanceOf[Write[Any]].n).sum)
    }
}
trait Low { given fromDerived[A](using ev: Derived[Write[A]]): Write[A] = ev.instance }
object auto extends Write.Auto
import auto.*

case class Person(name: String, age: Int)
case class Contact(person: Person, address: Option[String])

def values[A](a: A)(implicit w: Write[A]): Int = w.n

@main def summonedallinlines(): Unit = println(values(Contact(Person("Bob", 42), Some("addr"))))
