package wrapped.kernel

import scala.compiletime.testing.typeCheckErrors

trait Semigroup[A]
trait Marker[A]
object Semigroup {
  def apply[A](implicit ev: Semigroup[A]): Semigroup[A] = ev
  implicit val forInt: Semigroup[Int] = new Semigroup[Int] {}
  implicit def forUnit: Semigroup[Unit] & Marker[Unit] = new Semigroup[Unit] with Marker[Unit] {}
  implicit def forList[A: Semigroup]: Semigroup[List[A]] & Marker[List[A]] =
    new Semigroup[List[A]] with Marker[List[A]] {}
}

class Table[K, V]
object Table {
  implicit def semigroupForTablesOfAnyKey[K, V: Semigroup]: Semigroup[Table[K, V]] =
    new Semigroup[Table[K, V]] {}
}

object Impl {
  type Type[K, V]
  implicit def forType[K, V: Semigroup]: Semigroup[Type[K, V]] = new Semigroup[Type[K, V]] {}
}

object Wrappedcandidates {
  def main(args: Array[String]): Unit = {
    println(typeCheckErrors("Semigroup[Table[Int, Int]]").size)
    typeCheckErrors("Semigroup[Table[Int, Char]]").foreach(e => println(e.message))
    typeCheckErrors("Semigroup[Impl.Type[Int, Char]]").foreach(e => println(e.message))
  }
}
