import scala.language.implicitConversions
trait HasT:
  type T
  val t: T
trait Name[A]:
  def name: String
given Name[Any] with
  def name = "Any"
given [X]: Name[X] with
  def name = "generic"
class Box(val n: Int):
  def get(s: String): String = s
class Ops[A](b: Box):
  def get(f: HasT => A)(using n: Name[A]): String = n.name
given [A]: Conversion[Box, Ops[A]] = Ops(_)
object Test:
  def main(args: Array[String]): Unit =
    println(Box(1).get((x: HasT) => x.t))
    println(Box(1).get((x: HasT) => { val y = x.t; y }))
