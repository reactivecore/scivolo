import scala.language.implicitConversions

trait Name[A]:
  def name: String
given [X]: Name[X] with
  def name = "generic"

class Box
class Ops[A](b: Box):
  def get(x: List[A])(using n: Name[A]): String = "list " + n.name
  def get(x: A)(using n: Name[A]): String = "one " + n.name
given [A]: Conversion[Box, Ops[A]] = Ops(_)

class Case
class Plain[A](c: Case):
  def get(x: List[A]): String = "list"
  def get(x: A): String = "one"
implicit def plain[A](c: Case): Plain[A] = Plain(c)

@main def overloadedconversionmembers(): Unit =
  println(Box().get(1))
  println(Box().get(List(1)))
  println(Case().get(1))
  println(Case().get(List("a")))
