import scala.language.implicitConversions

trait Element[+Ref]
type Base = Element[Any]
class Div extends Element[Int]

trait Modifier[-El <: Base]:
  def name: String
class Named(val name: String) extends Modifier[Base]

trait Renderable[-A]
object Renderable:
  implicit val strings: Renderable[String] = new Renderable[String] {}

trait LowPriority:
  implicit def textToModifier[A](value: A)(implicit r: Renderable[A]): Modifier[Base] = Named(s"text $value")
object Conversions extends LowPriority:
  implicit def seqToModifier[A, Collection[_], El <: Base](values: Collection[A])(implicit
      asModifier: A => Modifier[El]
  ): Modifier[El] = Named(s"sequence(${asModifier(values.toString.asInstanceOf[A]).name})")

import Conversions.*

def div(modifiers: Modifier[Div]*): String = modifiers.map(_.name).mkString(", ")

@main def divergentviews(): Unit =
  println(div("foo"))
  println(div("foo", Some("bar")))
