import scala.scalanative.unsafe.*

/** What the optimizer knows of values: a box made here and its primitive, and receivers that are not null. */
class Node(val value: Int, var next: Node) {
  def skip(n: Int): Node = if (n == 0) this else next.skip(n - 1)
  def constant: Int = 7
  final def unused: Int = 1
}
object Node {
  /** A method that only its module's lookup reaches with `null`. */
  def describe(n: Node): String = if (n == null) "none" else "node " + n.value
}

object known {
  @noinline def opaque[T](x: T): T = x
  @inline def isNull(x: Any): Boolean = x == null
  @inline def orElse(x: Any, other: Any): Any = if (x == null) other else x
  @inline def applied[A, B](x: A, f: A => B): B = f(x)

  def name(f: => Any): String = try String.valueOf(f) catch { case e: Throwable => e.getClass.getSimpleName }

  /** Boxes made here: compared with null, unboxed by inlined methods, kept and shared. */
  def boxes(i: Int): List[Any] = {
    val shared: Any = i
    List(isNull(i), isNull(i % 2 == 0), isNull(i.toChar), isNull(i.toLong), isNull(i / 2d), isNull(null), orElse(i.toByte, 1),
      applied(i, (x: Int) => x + 1), applied(i.toLong, (x: Long) => x << 33), applied(i % 2 == 0, (x: Boolean) => !x),
      applied(('a' + i % 25).toChar, (x: Char) => (x + 1).toChar), applied(i.toShort, (x: Short) => x * 2), applied(-0.0, (x: Double) => 1 / x),
      applied(Float.NaN, (x: Float) => x != x), shared, shared.asInstanceOf[Int] + 1, shared.equals(i), shared.hashCode)
  }

  /** A null pointer is boxed as null. */
  def pointers(p: Ptr[Byte]): List[Any] = {
    val q: Ptr[Byte] = null
    List(isNull(opaque(q)), isNull(opaque(p)), p == null, q == null, orElse(opaque(q), "null"), applied(p, (x: Ptr[Byte]) => x == null))
  }

  /** Receivers that are null, of calls whose result or method nobody needs; Scala Native makes some of
   *  these calls (docs/upstream-bugs.md 94). */
  def dropped(n: Node): Int = { n.unused; 3 }
  def second(n: Node): Int = { val a = n.constant; a + n.constant + n.unused }
  def branches(n: Node, first: Boolean): Int = { if (first) n.unused; println("between"); n.constant }
  def walk(n: Node): Int = { var at = n; var sum = 0; while (sum < 100) { sum += at.constant + at.value; at = at.next }; sum }
  def handled(n: Node): String = {
    var at = "start"
    try { at = "first"; n.unused; at = "second"; n.next.unused; at = "end"; at }
    catch { case e: NullPointerException => at + " " + (try { n.unused; "node" } catch { case e: NullPointerException => "null" }) }
  }

  def main(args: Array[String]): Unit = {
    List(0, 7, 300).foreach(i => println(boxes(i)))
    Zone { println(pointers(alloc[Byte]())) }
    println(pointers(null))
    val two = new Node(1, new Node(2, null))
    for (n <- List(two, null)) {
      println(List(name(dropped(n)), name(second(n)), name(branches(n, true)), name(branches(n, false)), name(walk(n))))
      println(List(handled(n), name(n.skip(1).value), name(n.skip(3)), Node.describe(n)))
    }
    println(handled(two.next))
    println((1 to 5).iterator.map(i => (1 to i).iterator.filter(_ % 2 == 0).sum).toList)
    println((10 to 1 by -3).iterator.drop(1).toList.mkString(",") + " " + (1 until 1).iterator.hasNext)
  }
}
