import scala.annotation.experimental
import scala.compiletime.testing.typeChecks

object Before:
  def show(): Unit =
    println(typeChecks("Children.refuseIfChildren[Colors]"))
    println(Children.names[Colors])
    println(Children.names[Outer.Shape])
    println(summon[scala.deriving.Mirror.SumOf[Outer.Shape]].ordinal(Outer.Shape.Sq))

sealed trait Colors
object Colors {
  case object Blue extends Colors
  case class Red(s: String) extends Colors
}

object Outer:
  sealed trait Shape
  object Shape:
    case class Circle(r: Int) extends Shape
    case object Sq extends Shape
  case class Tri(a: Int) extends Shape

sealed trait Pair
case class First() extends Pair
case class Second() extends Pair
object First

sealed trait Opened
case class Inside() extends Opened
class Maker:
  def make: Opened =
    class Local extends Opened
    new Local
object Opened

@experimental object Use:
  @kids def names(o: Opened): String = ""

  def main(args: Array[String]): Unit =
    Before.show()
    println(typeChecks("Children.refuseIfChildren[Colors]"))
    println(Children.names[Colors])
    println(Children.names[Outer.Shape])
    println(Children.names[Pair])
    val m = summon[scala.deriving.Mirror.SumOf[Pair]]
    println(scala.compiletime.constValueTuple[m.MirroredElemLabels])
    println(Children.names[Opened])
    println(names(Inside()))
