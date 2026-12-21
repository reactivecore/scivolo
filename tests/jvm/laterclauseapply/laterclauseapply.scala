class Row(val name: String):
  def apply(i: Int): String = s"$name row $i"
  def apply(s: String): String = s"$name row string $s"
class Table:
  def apply(x: Int): Row = new Row("value")
  def apply(x: Int)(f: Int => Int): String = s"function ${f(x)}"
class Curried:
  def f(x: Int): Int => String = y => s"function value ${x + y}"
  def f(x: Int)(y: String): String = s"clause $x $y"
  def g[A](x: A): List[A] = List(x)
  def g[A](x: A)(s: String): String = s"g clause $x $s"
@main def laterclauseapply(): Unit =
  val t = new Table
  println(t(1)(2))
  println(t(1)("k"))
  println(t(1)((i: Int) => i + 1))
  val c = new Curried
  println(c.f(1)(2))
  println(c.f(1)("a"))
  println(c.g("q")(0))
  println(c.g("q")("s"))
