package sdb4

import scala.collection.mutable
import scala.collection.mutable.{ArrayBuffer, ListBuffer as LB}
import scala.math.max
import scala.concurrent.*
import scala.annotation.targetName

class Box[T](val value: T):
  var count: Int = 0
  def get: T = value
  private[sdb4] def inner = count

object Box:
  def make[A](a: A): Box[A] = new Box(a)

@deprecated("old", "1.0")
class Old

case class Point(x: Int, y: Int)

trait Shape:
  def area: Double

class Square(side: Double) extends Shape:
  def area: Double = side * side
end Square

object Refs:
  val b = Box.make(1)
  val n: Int = b.value + b.count
  def named(first: Int, second: String = "s"): String = second * first
  val s = named(second = "x", first = 2)
  b.count = 3
  var v = 1
  v = v + 1
  val buf = ArrayBuffer(1, 2)
  val lb = LB[Int]()
  val m = mutable.Map.empty[String, Int]
  val p = Point(1, 2)
  val Point(px, py) = p
  val q = p.copy(y = 4)
  val mx = max(1, 2)
  val ord = summon[Ordering[Int]]
  @targetName("plusOp") def +++(o: Int): Int = o
  val sq: Shape = new Square(2.0)
  val f: Int => Int = x => x + 1
  def loop(xs: List[Int]): Int = xs match
    case Nil => 0
    case h :: t => h + loop(t)
  val tpl: (Int, String) = (1, "a")
  type Alias = Map[String, List[Int]]
  val o = new Old
  export b.get
