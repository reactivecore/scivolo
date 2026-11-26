package subset

import scala.deriving.Mirror

object Main:
  def name(s: Shape): String = s match
    case Circle(r) => s"circle $r"
    case Rect(w, h) => s"rect $w $h"
    case Dot => "dot"

  def color(c: Color): String = c match
    case Color.Red => "red"
    case Color.Green => "green"
    case Color.Mixed(r, g) => s"mixed $r $g"

  def main(args: Array[String]): Unit =
    val shapes = List(Shape.unit, Rect(2.0), Dot, Circle(2.0).copy(r = 0.5))
    println(shapes.map(name).mkString(", "))
    println(shapes.sorted.map(_.area).mkString(", "))
    println(List(Color.Red, Color.Green).map(color) :+ color(Color.Mixed(1, 2)))
    println(Size.values.toList :+ Size.valueOf("Big") :+ Size.Small.ordinal)
    println(Color.Mixed(1, 2).rgb)
    val c = Counter()
    println(c.bump(square(3)))
    println(s"$greeting ${twice(21)} ${describe(1)} ${describe("x")}")
    val m = Meters(1.5) + Meters(2.0)
    println(m.value)
    println(s"${5.shown} ${(Dot: Shape).shown} ${summon[Show[Int]].show(7)}")
    println(Rect(3.0, 4.0) == Rect(3.0, 4.0))
    println(Units.scaled(Units.SCALE) + new Units().offset())
    val item = Item(3)
    println(s"${item.label()} ${item.label()} ${item.extra} ${item.oldId}")
    println((Wrapped(2).doubled ++ Wrapped(1)).underlying)
    given Point = Point(4, 5)
    println(s"${Registry.Entry("k").describe} ${Registry.sum(1, 2, 3)} ${Registry.lazily(4)}")
    println(Point(1, 2) == Point(1, 2))
    val arity = summon[Arity[Pair]]
    println(s"${arity.arity} ${arity.names}")
    val sum = implicitly[Mirror.SumOf[Shape]]
    println(s"${sum.ordinal(Dot)} ${sum.ordinal(Rect(1.0))}")
    println(s"${pick(true) + 1} ${display(5)} ${Peeker().look} ${Exports.get} ${legacy.bump(1)}")

class Peeker extends Box[Int](9):
  def look: Int = peek + content

class Item(id: Int) extends Base(id, "a", "b") with Named:
  def name: String = s"item$id"
