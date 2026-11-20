import scala.language.implicitConversions
trait Name[A]:
  def name: String
given Name[Boolean] with
  def name = "Boolean"
given [X]: Name[X] with
  def name = "generic"
class Box:
  def put(s: String): String = s
class Ops[A](b: Box):
  def put(xs: A*)(using n: Name[A]): String = n.name
given [A]: Conversion[Box, Ops[A]] = Ops(_)
object Test:
  def main(args: Array[String]): Unit =
    println(Box().put(true, true))
