import java.util.function.{Function as JFunction, ToIntFunction}
import scala.language.implicitConversions

type Row = (a: Int, b: String)
type Selected[X] = X match
  case Int => (Int, String)
  case String => Row

@FunctionalInterface
trait Sam[A]:
  def run(a: A): Int

@FunctionalInterface
trait Consumer:
  def accept(row: Row): Unit

abstract class Abstract:
  def run(row: Row): Int

case class Pair(a: Int, b: String)
case class Big(value: Long)

val row: Row = (a = 1, b = "xx")

class Members:
  def named(f: Sam[Row]): String = s"member ${f.run(row)}"
  def tuple(f: Sam[(Int, String)]): String = s"member ${f.run((1, "xx"))}"
  def wild(f: Sam[? >: Row]): String = s"member ${f.run(row)}"
  def matched(f: Sam[Selected[String]]): String = s"member ${f.run(row)}"
  def nullable(f: Sam[Row] | Null): String = "member"
  def upper[F <: Sam[Row]](f: F): String = s"member ${f.run(row)}"
  def partial(f: PartialFunction[Row, Int]): String = s"member ${f(row)}"
  def java(f: JFunction[Row, Integer]): String = s"member ${f(row)}"
  def javaTuple(f: ToIntFunction[? >: (Int, String)]): String = s"member ${f.applyAsInt((1, "xx"))}"
  def jdk(f: Comparable[(Int, String)]): String = s"member ${f.compareTo((1, "xx"))}"
  def jdkOther(f: Comparable[Integer]): String = "member"
  def function(f: ((Int, String)) => Int): String = s"member ${f((1, "xx"))}"
  def consumer(f: Consumer): String =
    f.accept(row)
    "member"
  def pair(f: Sam[Pair]): String = "member"
  def wildPair(f: Function1[? >: Row, Int]): String = "member"

class Converted:
  def named(f: (Int, String) => Int): String = "conversion"
  def tuple(f: (Int, String) => Int): String = "conversion"
  def wild(f: (Int, String) => Int): String = "conversion"
  def matched(f: (Int, String) => Int): String = "conversion"
  def nullable(f: (Int, String) => Int): String = "conversion"
  def upper(f: (Int, String) => Int): String = "conversion"
  def partial(f: (Int, String) => Int): String = "conversion"
  def java(f: (Int, String) => Int): String = "conversion"
  def javaTuple(f: (Int, String) => Int): String = "conversion"
  def jdk(f: (Int, String) => Int): String = "conversion"
  def jdkOther(f: (Int, String) => Int): String = "conversion"
  def function(f: (Int, String) => Int): String = "conversion"
  def consumer(f: (Int, String) => Int): String = "conversion"
  def pair(f: (Int, String) => Int): String = "conversion"
  def wildPair(f: (Int, String) => Int): String = s"conversion ${f(1, "xx")}"

given Conversion[Members, Converted] = _ => Converted()
given Conversion[Int, Big] = i => Big(i)

def plus(a: Int, b: String): Int = a + b.length
def wide(a: Any, b: Any): Int = 7
def poly[A, B](a: A, b: B): Int = 9
def big(a: Big, b: CharSequence): Int = 11
def defaulted(a: Int, b: String = "q"): Int = 14
def over(a: Int, b: String): Int = 10
def over(a: (Int, String)): Int = 13

@main def tupledreferences =
  val m = Members()
  println(m.named(plus))
  println(m.named({ plus }))
  println(m.named(wide))
  println(m.named(poly))
  println(m.named(poly[Int, String]))
  println(m.named(big))
  println(m.named(defaulted))
  println(m.tuple(poly))
  println(m.wild(plus))
  println(m.matched(plus))
  println(m.nullable(plus))
  println(m.upper(plus))
  println(m.partial(plus))
  println(m.java(plus))
  println(m.javaTuple(poly))
  println(m.jdk(plus))
  println(m.jdkOther(plus))
  println(m.function(poly))
  println(m.consumer(plus))
  println(m.consumer(over))
  println(m.pair(plus))
  println(m.wildPair(over))
  println(m.wildPair(plus))
  println(Map(1 -> "xx").map(poly[Int, String]))
  val sam: Sam[Row] = if m.hashCode == 0 then wide else plus
  println(sam.run(row))
