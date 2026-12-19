/** Conditions of several parts, whose parts and sides print or count what ran. */
object conditions {
  var ran = ""
  def part(name: String, b: Boolean): Boolean = { ran += name; b }
  def take(): String = { val r = ran; ran = ""; r }

  def and(a: Boolean, b: Boolean, c: Boolean): Int = if (part("a", a) && part("b", b) && part("c", c)) 1 else 2
  def or(a: Boolean, b: Boolean, c: Boolean): Int = if (part("a", a) || part("b", b) || part("c", c)) 1 else 2
  def mixed(a: Boolean, b: Boolean, c: Boolean): Int = if ((part("a", a) || part("b", b)) && !part("c", c)) 1 else 2
  def nested(a: Boolean, b: Boolean, c: Boolean): Int =
    if (if (part("a", a)) part("b", b) else !part("c", c)) 1 else 2

  /** The condition is read again after it decided. */
  def again(a: Boolean, b: Boolean): String = {
    val both = part("a", a) && part("b", b)
    if (both) s"yes $both" else s"no $both"
  }
  /** The sides get values of the parts. */
  def passed(a: Int, b: Int): Int = {
    val (low, high) = if (a < b && b - a < 10) (a, b) else (b, a)
    low * 1000 + high
  }

  @inline def small(n: Int): Boolean = if (n < 0) false else if (n == 5) true else n < 4
  def inlined(n: Int): String = if (small(n)) "small" else "large"

  /** Loops that end by one of several conditions. */
  def index(s: String, c: Char): Int = {
    var i = 0
    while (i < s.length && s.charAt(i) != c) i += 1
    i
  }
  def skip(xs: Array[Int]): Int = {
    var i = 0; var sum = 0
    while (i < xs.length && (xs(i) >= 0 || { sum -= 1; i > 2 })) { sum += xs(i); i += 1 }
    sum * 100 + i
  }
  def known(s: String): Int = if (s != null && s.length > 2) s.length else if (s == null || s.isEmpty) -1 else 0
  def caught(a: Array[Int], n: Int): String =
    try if (n < 5 && a(n) > 1 || a(n - 3) == 1) "in" else "out"
    catch { case _: ArrayIndexOutOfBoundsException => "beyond" }
  def matched(x: Any): String = x match {
    case n: Int if n > 3 && n < 9 => s"int $n"
    case s: String if s.length == 1 || s == "ab" => s"short $s"
    case _: Int | _: String => "other"
    case _ => "none"
  }

  def main(args: Array[String]): Unit = {
    val bools = List(true, false)
    for (a <- bools; b <- bools; c <- bools)
      println(List[(Boolean, Boolean, Boolean) => Int](and, or, mixed, nested).map(f => s"${f(a, b, c)}${take()}").mkString(" "))
    for (a <- bools; b <- bools) println(s"${again(a, b)} ${take()}")
    println(List((1, 5), (5, 1), (1, 50), (3, 3)).map(passed(_, _)))
    println((-1 to 6).map(inlined))
    println(List(index("hello", 'l'), index("hello", 'x'), index("", 'a')))
    println(List(Array(1, 2, 3), Array(1, -2, 3), Array(1, 2, 3, -4, 5), Array[Int]()).map(skip))
    println(List(null, "", "ab", "abc").map(known))
    println((0 to 8).map(caught(Array(1, 2, 0, 1), _)))
    println(List(2, 4, 9, "a", "ab", "abc", 1.5, null).map(matched))
  }
}
