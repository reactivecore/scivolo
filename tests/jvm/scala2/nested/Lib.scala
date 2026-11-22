package nested

class Outer(val base: Int) {
  class Inner(val k: Int) {
    def sum: Int = base + k
  }
  object Counter {
    def next: Int = base + 100
  }
  final class Ops(x: Int) {
    def twice: Int = x * 2
  }
  def inner(k: Int): Inner = new Inner(k)
  def total(i: Inner): Int = i.sum * 2
}

trait Syntax {
  final class StringOps(val s: String) {
    def shout: String = s.toUpperCase
  }
  implicit def stringOps(s: String): StringOps = new StringOps(s)
}

object strings extends Syntax

class Box[A](val a: A) {
  case class Cell(b: A, n: Int)
  def cell(n: Int): Cell = Cell(a, n)
  trait Shown { def show: String = "shown " + a }
}

trait Newtype {
  type Base
  trait Tag extends Any
  type Type[A] <: Base with Tag
}

object Ids extends Newtype {
  def apply(s: String): Type[String] = s.asInstanceOf[Type[String]]
  def value(t: Type[String]): String = t.asInstanceOf[String]
}
