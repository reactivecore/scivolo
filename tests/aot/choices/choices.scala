/** Conditionals that only choose a value, alone, nested and in loops, beside ones that do more. */
object choices {
  final case class Pair(a: Int, b: Long)
  var calls = 0
  def called(n: Int): Int = { calls += 1; n }

  def compare(a: Int, b: Int): Int = if (a == b) 0 else if (a < b) -1 else 1
  def clamp(n: Int, low: Int, high: Int): Int = if (n < low) low else if (n > high) high else n
  def largest(a: Long, b: Long, c: Long): Long = { val m = if (a > b) a else b; if (m > c) m else c }
  def least(a: Double, b: Double): Double = if (a < b) a else b
  def name(b: Boolean): String = if (b) "yes" else "no"
  def both(a: Boolean, b: Boolean): Boolean = a && b || !a && !b
  def small(n: Int): Byte = if (n > 100) 100 else n.toByte
  def unsigned(n: Int): Long = if (n < 0) n.toLong + (1L << 32) else n.toLong
  def divided(a: Int, b: Int): Int = if (b == 0) -1 else a / b
  def element(xs: Array[Int], i: Int): Int = if (i < xs.length) xs(i) else -1
  def effects(n: Int): Int = if (n > 0) called(n) else 0
  def length(s: String): Int = if (s == null) 0 else s.length
  def swapped(n: Int): Int = {
    var a = 1; var b = 2; var i = 0
    while (i < n) { if (i % 3 == 0) { val t = a; a = b; b = t } else a = a + b; i += 1 }
    a * 1000 + b
  }
  def collatz(start: Int): Int = {
    var n = start.toLong; var steps = 0
    while (n != 1) { n = if ((n & 1) == 0) n >> 1 else 3 * n + 1; steps += 1 }
    steps
  }
  def found(xs: Array[Int], x: Int): Int = {
    var i = 0; var at = -1
    while (i < xs.length) { at = if (xs(i) == x && at < 0) i else at; i += 1 }
    at
  }

  def main(args: Array[String]): Unit = {
    val ns = List(Int.MinValue, -1, 0, 1, 7, 200, Int.MaxValue)
    println(for (a <- ns) yield for (b <- ns) yield compare(a, b))
    println(ns.map(clamp(_, -1, 7)))
    println(largest(1, 2, 3) + largest(3, 1, 2) * 10 + largest(1, 3, 2) * 100)
    println((least(1.5, 2.5), least(Double.NaN, 1.0), least(1.0, Double.NaN), 1 / least(0.0, -0.0)))
    println((name(true), name(false)))
    println(for (a <- List(true, false); b <- List(true, false)) yield both(a, b))
    println((ns.map(small), ns.map(unsigned)))
    println(ns.map(divided(100, _)))
    println(List(0, 2, 3).map(element(Array(5, 6, 7), _)))
    println((ns.map(effects), calls))
    println((length(null), length("abc")))
    println((0 to 8).map(swapped))
    println((1 to 12).map(collatz))
    println((found(Array(4, 5, 5, 6), 5), found(Array(4), 5)))
    val pairs = ns.map(n => if (n > 0) Pair(n, 1L) else Pair(0, n.toLong))
    println(pairs.map(p => p.a + p.b))
    println(scala.util.Random(5).shuffle((1 to 40).toList).sorted == (1 to 40).toList)
  }
}
