import scala.annotation.tailrec
import scala.scalanative.annotation.alwaysinline

class First(val k: Int) extends RuntimeException("first " + k)
class Second(val k: Int) extends RuntimeException("second " + k)

/** Inlined methods with exception handlers, loops, recursion and several returns. */
object inlined {
  val log = new StringBuilder

  @alwaysinline def guarded(n: Int): Int =
    try { if (n % 2 == 0) throw new First(n) else n }
    catch { case e: First if e.k > 4 => throw new Second(e.k) case e: First => -e.k }
    finally log.append(n).append(',')
  @alwaysinline def twice(n: Int): Int = try guarded(n) + guarded(n + 1) catch { case e: Second => e.k * 100 }

  @alwaysinline def depth(n: Int): Int = if (n <= 0) 0 else 1 + depth(n - 1)
  @alwaysinline def ping(n: Int): Int = if (n <= 0) 0 else pong(n - 1) + 1
  @alwaysinline def pong(n: Int): Int = if (n <= 0) 100 else ping(n - 1) + 1
  @alwaysinline def sum(n: Int): Int = {
    @tailrec def go(i: Int, s: Int): Int = if (i == 0) s else go(i - 1, s + i)
    go(n, 0)
  }

  @alwaysinline def select(n: Int): Any = n match {
    case 0 => ()
    case 1 => null
    case 2 => 2
    case 3 => "3"
    case _ => throw new First(n)
  }
  @alwaysinline def refuse(n: Int): Unit = if (n == 1) throw new First(1)

  @inline def outcome(f: () => Unit): String =
    try { f(); "ok" } catch { case e: First => "1" + e.k case e: Second => "2" + e.k case t: Throwable => "other" }

  @inline def returns(n: Int): Int = { if (n == 0) return 5; if (n == 1) return 6; n * 2 }
  @inline def leaves(n: Int): Int = {
    var i = 0
    while (i < 10) { try { if (i == n) return i * 10 } finally log.append('f'); i += 1 }
    -1
  }

  @inline def nested(n: Int): String = {
    var s = "a"
    try {
      try { if (n == 0) throw new First(0); if (n == 1) throw new Second(1); s += "b" }
      catch { case _: First => s += "c"; refuse(1) }
      finally s += "d"
      s += "e"
    } catch { case e: First => s += "f" + e.k }
    finally s += "g"
    s
  }

  @inline def first(a: Int, b: Int): Int = a
  def swaps(a: Int, b: Int, n: Int): (Int, Int) = {
    var x = a; var y = b; var i = 0
    while (i < n) { val t = first(y, x); y = first(x, y); x = t; i += 1 }
    (x, y)
  }

  def main(args: Array[String]): Unit = {
    println((0 to 7).map(twice))
    println(log)
    log.clear()
    println((depth(20), ping(9), ping(10)))
    println((0 to 5).map(sum))
    println((0 to 3).map(select).toList)
    println(List(outcome(() => select(9)), outcome(() => refuse(0)), outcome(() => refuse(1)), outcome(() => guarded(6))))
    println(outcome(() => outcome(() => refuse(1))))
    println((0 to 3).map(returns))
    println((0 to 2).map(n => try nested(n) catch { case e: Second => e.getMessage }))
    log.clear()
    println((leaves(3), leaves(20), log))
    println(swaps(1, 2, 5))
    println(outcome(() => try { refuse(1); log.append("no") } catch { case e: First => throw new Second(e.k + 1) }))
  }
}
