import scala.annotation.switch
import scala.scalanative.annotation.alwaysinline
import scala.scalanative.unsafe.*

/** Stack slots of inlined methods, addresses that are never null, and blocks with one way in. */
object addresses {
  @noinline def opaque[T](x: T): T = x

  /** Counts up in a slot that is zero each time the method starts. */
  @inline def counted(n: Int): Int = { val p = stackalloc[Int](); !p = !p + n; !p = !p + 1; !p }
  @inline def swapped(a: Long, b: Long): Long = {
    val (p, q) = (stackalloc[Long](), stackalloc[Long]())
    !p = a; !q = b
    val t = !p; !p = !q; !q = t
    !p * 1000 + !q
  }
  @inline def nested(n: Int): Int = { val p = stackalloc[Int](); !p = counted(n); !p + counted(!p) }
  /** Slots that stay: of several values, in a loop (there Scala Native reads other memory, docs/upstream-bugs.md
   *  78), of a count not known. */
  @inline def several(n: Int): Int = { val p = stackalloc[Int](4); p(n % 4) = p(n % 4) + n; p(0) + p(1) + p(2) + p(3) }
  @inline def looped(n: Int): Int = {
    var last: Ptr[Int] = null; var i = 0; var sum = 0
    while (i < n) { val p = stackalloc[Int](); !p = !p + i; if (last != null) sum += !last; last = p; i += 1 }
    sum
  }
  @inline def sized(n: Int): Int = { val p = stackalloc[Int](n); p(n - 1) = p(n - 1) + n; p(n - 1) + p(0) }
  @inline def failing(n: Int): Int = { val p = stackalloc[Int](); !p = !p + n; if (!p > 2) throw new IllegalStateException("" + !p); !p }
  def recursive(n: Int): Int = { val p = stackalloc[Int](); !p = n; if (n > 0) recursive(n - 1) + counted(!p) else !p }

  def loops(): List[Int] = {
    var (a, c, d, e, f) = (0, 0, 0, 0, 0); var b = 0L
    for (i <- 1 to 1000) { a += counted(i); b += swapped(i, 1); c += nested(i); d += several(i); e += looped(i % 5); f += sized(i % 7 + 1) }
    List(a, b.toInt, c, d, e, f)
  }
  def handled(n: Int): Int = { var sum = 0; for (i <- 0 to n) sum += (try failing(i) catch { case e: IllegalStateException => -i }); sum }

  /** Addresses of slots, fields and null as pointers. */
  class Field { @volatile var n: Int = 5; val atomic = new java.util.concurrent.atomic.AtomicInteger(3) }
  @alwaysinline def isNull(p: Ptr[?]): Boolean = p == null
  def pointers(f: Field): List[Any] = {
    val p = stackalloc[Int]()
    val none: Ptr[Int] = null
    val won = f.atomic.compareAndSet(3, 4)
    List(isNull(p), p == null, isNull(none), none == null, isNull(opaque(p)), isNull(opaque(none)), opaque(p) == p,
      won, f.atomic.compareAndSet(3, 5), f.atomic.incrementAndGet(), f.atomic.getAndUpdate(_ * 2), f.atomic.get)
  }

  /** Branches and cases on constants, with code that is not reached. */
  @inline def choose(n: Int, x: => Int): String = (n: @switch) match {
    case 0 => "zero"
    case 1 => "one " + x
    case 2 => val r = x; if (r > 0) "positive" else "negative"
    case -5 => "minus five"
    case _ => "other " + n
  }
  @inline def stop(b: Boolean): Int = if (b) throw new IllegalArgumentException("stop") else 1
  @inline def pick(b: Boolean, s: String): String = { val r = if (b) s else null; if (r == null) "none" else r }
  def stopped(): String = { var at = 0; try { at = 1; val n = stop(true); at = 2; "after " + n } catch { case e: IllegalArgumentException => e.getMessage + at } }
  def merged(n: Int): Int = { var i = 0; var s = 0; while (if (true) i < n else n < i) { s += (if (true) i else n); i += 1 }; s }

  def main(args: Array[String]): Unit = {
    println(loops())
    println((handled(5), recursive(20)))
    println(pointers(new Field))
    println(List(choose(0, 1), choose(1, args.length), choose(2, 5), choose(2, -5), choose(-5, 1), choose(9, 1), choose(opaque(1), 8)))
    println((stopped(), pick(true, "some"), pick(false, "some"), pick(true, opaque(null)), merged(5)))
    println(try { stop(false) + stop(opaque(true)) } catch { case e: IllegalArgumentException => e.getMessage })
  }
}
