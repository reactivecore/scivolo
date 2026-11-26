// Calls whose member takes another number of arguments, retried on the qualifier converted to a
// member that takes them as given, or as one tuple.
import scala.language.implicitConversions

class Box(val n: Int):
  def pair(x: Int): String = s"one $x"
  def tuple(x: Int): String = s"one $x"
  def sum(p: (Int, Int)): String = s"box ${p._1 + p._2}"

object Box:
  implicit def toWide(b: Box): Wide = Wide(b)

class Wide(b: Box):
  def pair(x: Int, y: Int): String = s"two $x $y"
  def tuple(p: (Int, Int)): String = s"tuple $p"
  def sum(x: Int, y: Int): String = s"wide ${x + y}"

@main def arityviews(): Unit =
  println(Box(1).pair(3, 4))
  println(Box(1).pair(3))
  println(Box(1).tuple(3, 4))
  println(Box(1).sum(3, 4))
