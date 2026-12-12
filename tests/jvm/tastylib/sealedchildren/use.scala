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

object Use:
  def main(args: Array[String]): Unit =
    Before.show()
    println(typeChecks("Children.refuseIfChildren[Colors]"))
    println(Children.names[Colors])
    println(Children.names[Outer.Shape])
