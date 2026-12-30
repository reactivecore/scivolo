import scala.annotation.targetName
import scala.language.implicitConversions

// A constant widens to the parameter of an implicit method that ranks above a more general one.

class R(val s: String)

trait LowR {
  given low: [T] => Conversion[T, R] = _ => R("low")
}

object R extends LowR {
  implicit def fromLong(a: Long): R = R("long")
}

class Tagged(val s: String)

trait LowTagged {
  implicit def low[X](x: X): Tagged = Tagged("low")
}

object Tagged extends LowTagged {
  implicit def fromLong[A <: Long](a: => A)(using DummyImplicit): Tagged = Tagged("long")
}

class Plus(s: String) {
  def tell: String = s
  def +++(o: Plus): String = s + "+++" + o.tell
}

trait LowPlus {
  given low: [T] => Conversion[T, Plus] = _ => Plus("low")
}

object Pluses extends LowPlus {
  implicit def fromLong(a: Long): Plus = Plus("long")
}

// The expected type fixes what the constant converts to before it is converted and before the
// implicit arguments are searched.

trait Num[A](val name: String)

object Num {
  given Num[Int]("Int")
  given Num[Long]("Long")
  given Num[Double]("Double")
}

class Vec[A](val s: String) {
  @targetName("plus")
  def +(o: Vec[A]): Vec[A] = Vec(s + "+" + o.s)
}

trait LowVec {
  implicit def low[A](a: Any): Vec[A] = Vec("low")
}

object Vec extends LowVec {
  implicit def of[A](a: A)(using n: Num[A]): Vec[A] = Vec(n.name + a)
}

class Cell[A](val s: String)

trait LowCell {
  implicit def low[A](a: Any): Cell[A] = Cell("low")
}

object Cell extends LowCell {
  implicit def of[A](a: A): Cell[A] = Cell("" + a)
}

// The receiver of an extension method of a given widens too.

trait Ops[T](n: String) {
  extension (t: T) {
    def show: String = n + " " + t
    def two(o: T): String = n + " " + t + o
  }
}

trait LowOps {
  given low: [T] => Ops[T]("low")
}

object Ops extends LowOps {
  given Ops[Long]("long")
}

def show(xs: R*): Unit = println(xs.map(_.s).mkString(" "))
def tagged(xs: Tagged*): Unit = println(xs.map(_.s).mkString(" "))
def vec[A](v: Vec[A]): Unit = println(v.s)

@main def numericviews(): Unit = {
  val i = 3
  val c = 'd'
  show('c', 1, 1.0f, 1.0, 1L, (1: Byte), (1: Short), i, c, true, "s", -1, 1 + 2)
  val result: R = if i == 3 then 1 else 'c'
  println(result.s)
  tagged(1, 1L, 'c', 1.0, i)

  {
    import Pluses.{*, given}
    println(1.tell + " " + 'c'.tell + " " + 1f.tell + " " + i.tell)
    println(1 +++ 2)
    println(i +++ 'c')
  }

  vec(1)
  vec[Long](1)
  vec[Double]('c')
  vec(Vec[Double]("v") + 1)
  println((1: Cell[Byte]).s + " " + (97: Cell[Char]).s + " " + (1: Cell[Double]).s + " " + (1000: Cell[Byte]).s)

  import Ops.given
  println(1.show + " " + 'c'.show + " " + i.show + " " + 1f.show + " " + 1.two(2))
}
