import scala.compiletime.testing.typeCheckErrors

trait Semi[A]
object Semi {
  def apply[A](implicit ev: Semi[A]): Semi[A] = ev
  implicit def semiTuple[A: Semi, B: Semi]: Semi[(A, B)] = new Semi[(A, B)] {}
}

trait Newtype2 {
  type Base
  trait Tag extends Any
  type Type[A, +B] <: Base & Tag
}

sealed abstract class NemInstances {
  implicit def semiForNem[K, A: Semi]: Semi[NemImpl.Type[K, A]] = new Semi[NemImpl.Type[K, A]] {}
}
object NemImpl extends NemInstances with Newtype2

trait Show[A]
trait Ord[A]
object Ord { given ordList[A](using Show[A]): Ord[List[A]] = new Ord[List[A]] {} }
trait N { type T }
trait L { type T <: List[Int] }
trait J { type T >: List[Int] }
object S extends L with J with N
trait K { type T >: List[Int] <: List[Int] }
object Q extends K with N
object P extends N

object newtypegivens {
  type Nem[K, +A] = NemImpl.Type[K, A]
  def main(args: Array[String]): Unit = {
    typeCheckErrors("Semi[Nem[Int, Char]]").foreach(e => println((e.message, e.column)))
    typeCheckErrors("summon[Ord[S.T]]").foreach(e => println((e.message, e.column)))
    typeCheckErrors("summon[Ord[Q.T]]").foreach(e => println((e.message, e.column)))
    typeCheckErrors("summon[Ord[P.T]]").foreach(e => println((e.message, e.column)))
  }
}
