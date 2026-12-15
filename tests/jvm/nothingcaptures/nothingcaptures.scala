import scala.compiletime.*

sealed trait Foo[A]
final class Bar extends Foo[Nothing]
class Baz extends Foo[Nothing]
final class Qux extends Foo[Int]
trait Inv[A]
sealed trait Fb[A <: AnyVal]
final class FbN extends Fb[Nothing]
class FbI extends Fb[Int]
final class Nil0 extends Inv[Nothing]

type E1[T] = T match
  case Foo[_] => "w"
type E2[T] = T match
  case Foo[t] => "t"
type E3[T] = T match
  case Fb[t] => "b"
  case _ => "no"
type E4[T] = T match
  case Inv[t] => "i"
  case _ => "no"
type E5[T] = T match
  case Foo[String] => "s"
  case _ => "no"

object Test {
  def main(args: Array[String]): Unit = {
    println(constValue[E1[Bar]])
    println(constValue[E2[Bar]])
    println(constValue[E1[Baz]])
    println(constValue[E2[Baz]])
    println(constValue[E3[FbN]])
    println(constValue[E3[FbI]])
    println(constValue[E3[Qux]])
    println(constValue[E4[Nil0]])
    println(constValue[E5[Qux]])
  }
}
