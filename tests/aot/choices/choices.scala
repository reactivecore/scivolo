/** Conditionals that only choose a value, alone, nested and in loops, beside ones that do more. */
object choices {
  final case class Pair(a: Int, b: Long)
  var calls = 0
  def called(n: Int): Int = { calls += 1; n }

  def compare(a: Int, b: Int): Int = if (a == b) 0 else if (a < b) -1 else 1
  def clamp(n: Int, low: Int, high: Int): Int = if (n < low) low else if (n > high) high else n
  def largest(a: Long, b: Long, c: Long): Long = { val m = if (a > b) a else b; if (m > c) m else c }
  def least(a: Double, b: Double): Double = if (a < b) a else b
  def greatest(a: Float, b: Float): Float = if (a >= b) a else b
  def notLess(a: Double, b: Double): Int = if (!(a < b)) 1 else 2
  def whole(b: Boolean, d: Double): Int = if (b) d.toInt else -7
  def narrow(b: Boolean, n: Int): (Byte, Short, Char) =
    (if (b) n.toByte else Byte.MinValue, if (b) n.toShort else -1, if (b) n.toChar else 'z')
  def orNull(b: Boolean, s: String): String = if (b) s else null
  def orUnit(b: Boolean): Any = if (b) () else "other"
  def name(b: Boolean): String = if (b) "yes" else "no"
  def both(a: Boolean, b: Boolean): Boolean = a && b || !a && !b
  def small(n: Int): Byte = if (n > 100) 100 else n.toByte
  def unsigned(n: Int): Long = if (n < 0) n.toLong + (1L << 32) else n.toLong
  def divided(a: Int, b: Int): Int = if (b == 0) -1 else a / b
  def element(xs: Array[Int], i: Int): Int = if (i < xs.length) xs(i) else -1
  def effects(n: Int): Int = if (n > 0) called(n) else 0
  def length(s: String): Int = if (s == null) 0 else s.length
  /** The test's result is read again after the choice. */
  def known(p: Pair): Int = {
    val there = p ne null
    val k = if (there) 1 else 2
    if (k == 2 && calls < 0) k else p.a + k
  }
  def caught(n: Int): Int =
    try { val d = if (n > 1) n else 0; 12 / d } catch { case _: ArithmeticException => if (n < 0) -1 else 1 }
  def matched(n: Int): Int = n match { case 0 => if (calls > 0) 1 else 2; case 1 => 7; case _ => if (n > 5) n else 5 }
  def three(b: Boolean, n: Int): Int = {
    var x = 1; var y = 2; var z = 3
    if (b) { x = n; y = n + 1; z = n + 2 } else { x = -n }
    x * 100 + y * 10 + z
  }
  /** Objects only the choice holds while others are allocated. */
  def newest(n: Int): Long = {
    var p = Pair(0, 0L); var i = 0; var sum = 0L
    while (i < n) { val q = Pair(i, i.toLong); p = if ((i & 3) == 0) q else p; sum += p.a + p.b; i += 1 }
    sum
  }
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
    val floats = List(Float.NaN, -0.0f, 0.0f, 2.5f)
    println(for (a <- floats) yield for (b <- floats) yield 1 / greatest(a, b))
    println((notLess(Double.NaN, 1), notLess(1, 1), notLess(0, 1)))
    println(List(1e20, Double.NaN, Double.NegativeInfinity, -2.9).map(whole(true, _)) :+ whole(false, 1))
    println((narrow(true, 70000), narrow(false, 1)))
    println((orNull(true, "s"), orNull(false, "s"), orUnit(true), orUnit(false)))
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
    println(try known(null) catch { case _: NullPointerException => "null" })
    println((known(Pair(4, 0)), List(-1, 0, 1, 3).map(caught), List(0, 1, 2, 9).map(matched)))
    println((three(true, 4), three(false, 4), newest(300000)))
    val pairs = ns.map(n => if (n > 0) Pair(n, 1L) else Pair(0, n.toLong))
    println(pairs.map(p => p.a + p.b))
    println(scala.util.Random(5).shuffle((1 to 40).toList).sorted == (1 to 40).toList)
  }
}
