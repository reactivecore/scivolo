import scala.annotation.static

class Frames(val n: Int)

object Frames:
  @static private[this] val suffix: String = "!"
  @static private[this] var calls: Int = 0
  @static val table: PartialFunction[Any, String] = { case s: String => low(s) + suffix }
  @static def only(xs: List[Any]): List[String] = xs.collect { case s: String => low(s) }
  @static def low(s: String): String = s.toLowerCase
  @static private[this] def count(s: String): String = { calls += 1; s + suffix + calls }
  @static def counted(xs: List[Any], end: String): List[String] =
    xs.collect { case s: String if low(s) != "b" => calls += 10; count(s) + end }
  @static def nested(xs: List[Any], k: Int): List[List[String]] =
    xs.collect { case n: Int => List("X", "Y").map(s => low(s) + suffix + (n + k)) }
  @static def deep(xs: List[Any]): List[String] =
    xs.collect { case ys: List[?] => ys.collect { case s: String => count(low(s)) }.mkString }
  @static def local(k: Int): String =
    class Low { val first = low("F"); def get = first + count("G") + k }
    new Low().get
  def plain: String = "object"
  @static def through(xs: List[Any]): List[String] =
    xs.collect { case s: String => Frames.plain + low(s) }

@main def Test(): Unit =
  println(Frames.only(List("A", 1)))
  println(Frames.counted(List("A", "B", 1), "."))
  println(Frames.nested(List(1, "A"), 2))
  println(Frames.deep(List(List("C", 2, "D"), 1)))
  println(Frames.local(3))
  println(Frames.table("T"))
  println(Frames.through(List("A")))
