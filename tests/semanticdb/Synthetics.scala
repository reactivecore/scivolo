package sdb12

import scala.language.implicitConversions
import scala.concurrent.{ExecutionContext, Future}
import scala.collection.mutable

case class Meters(value: Double)

object Conversions:
  given Conversion[Int, Meters] = Meters(_)
  implicit def fromString(s: String): Meters = Meters(s.length)

trait Show[A]:
  def show(a: A): String

object Show:
  given Show[Int] with
    def show(a: Int): String = a.toString
  given [A](using s: Show[A]): Show[List[A]] with
    def show(as: List[A]): String = as.map(s.show).mkString(",")

extension (m: Meters)
  def +(o: Meters): Meters = Meters(m.value + o.value)
  def twice: Meters = m + m

implicit class RichInt(val i: Int):
  def squared: Int = i * i

class Box[T](val value: T)

object Synthetics:
  import Conversions.given
  import Conversions.fromString

  def describe[A](a: A)(using s: Show[A]): String = s.show(a)
  def ordered[A](xs: List[A])(implicit ord: Ordering[A]): List[A] = xs.sorted
  def total(m: Meters): Double = m.value

  val xs = List(1, 2, 3)
  val ys = xs.map(_ + 1)
  val sorted = xs.sorted
  val ord = ordered(List("b", "a"))
  val shown = describe(List(1, 2))
  val shown2 = summon[Show[Int]].show(3)
  val meters: Meters = 5
  val fromText = total("abc")
  val m2 = Meters(1).twice
  val sq = 3.squared
  val box = new Box(1)
  val arr = Array(1, 2)
  val opt = Option(1).getOrElse(0)
  val map = mutable.Map.empty[String, Int]
  map("a") = 1
  val pairs = for
    x <- xs
    y <- List('a', 'b')
  yield (x, y)
  for x <- xs do println(x)
  val tuple = (1, "a")
  val (p, q) = tuple
  def fut(using ExecutionContext): Future[Int] = Future(1).map(_ + 1)
  val maxi = xs.max
  val str = s"value ${xs.head}"
  val zipped = xs.zip(ys).toMap
  transparent inline def applied(f: Int => Int): Int = f(List(1).head)
  transparent inline def ascribed: Int = (Option(2).get: Int)
  inline def kept(f: Int => Int): Int = f(Option(1).get)
  def named[A](a: A, b: Int = 0): A = a
  val n = named(a = 1, b = 2)
  val quoted = s"${n}"
  val interfaces = classOf[String].getInterfaces.map(_.getName)
