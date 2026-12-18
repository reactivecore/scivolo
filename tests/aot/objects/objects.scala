import scala.annotation.tailrec

class Counter(val start: Int) { var n: Int = start; var last: String = null; def step(): Int = { n += 1; n } }
class Pair[A](val a: A, val b: Int) { var swaps = 0 }
/** A `val` read before its constructor assigns it, and one assigned on two paths. */
abstract class Early { val seen: String = describe; def describe: String }
class Late(val name: String) extends Early { def describe: String = "name " + name }
class Branches(n: Int) { val v: Int = if (n > 0) n else -n; private var w = 1; if (n > 2) w = n; def sum: Int = v + w }
class Second(val x: Int, var y: Int) { def this(x: Int) = { this(x, 1); y = x * 2 } }
class Throws(n: Int) { val before = n; if (n == 3) throw new IllegalArgumentException("three"); val after = n + before }
class Registered(val id: Int) { objects.registry = this :: objects.registry }
final class Node(val value: Int, val next: Node)
class Lock { var held = 0 }

/** Objects that stay in the method that creates them, and some that do not. */
object objects {
  var registry: List[Registered] = Nil
  @noinline def keep(x: AnyRef): AnyRef = x

  def counts(k: Int): List[Int] = {
    val out = List.newBuilder[Int]
    var i = 0
    while (i < k) { val c = new Counter(i); if (i % 2 == 0) c.step(); c.step(); out += c.n; i += 1 }
    out.result()
  }

  /** An object of the round before, whose fields must not be those of the new one. */
  def rounds(k: Int): String = {
    var previous: Counter = new Counter(100)
    val text = new StringBuilder
    for (i <- 0 until k) {
      val c = new Counter(i)
      if (c.last == null) c.last = "r" + i
      text.append(previous.n).append(c.last).append(' ')
      c.step()
      previous = c
    }
    text.toString
  }

  def handled(n: Int): String = {
    val c = new Counter(n)
    try { c.step(); val t = new Throws(n); c.n += t.after } catch { case e: IllegalArgumentException => c.last = e.getMessage }
    finally c.step()
    s"${c.n} ${c.last}"
  }

  def choose(b: Boolean): Int = {
    val p = new Pair("x", 1); val q = new Pair("yy", 2)
    val r = if (b) p else q
    r.swaps += 5
    p.swaps * 10 + q.swaps + r.b + r.a.length
  }

  @tailrec def build(n: Int, l: Node): Node = if (n == 0) l else build(n - 1, new Node(n, l))
  def total(l: Node): Int = { var s = 0; var at = l; while (at != null) { s += at.value; at = at.next }; s }

  def locked(n: Int): Int = { val l = new Lock; l.synchronized { l.held += n }; l.held }

  def iterators(n: Int): List[Any] = List(
    (for (i <- 0 until n; j <- 0 until 4 if (i + j) % 3 == 0) yield i * 10 + j).toList,
    Iterator.from(1).map(_ * 3).filter(_ % 2 == 0).takeWhile(_ < 40).toList,
    (1 to n).iterator.zipWithIndex.map { case (a, b) => a * b }.sum,
    Iterator(1, 2, 3).flatMap(i => Iterator.fill(i)(i)).mkString(","),
    List(3, 1, 2).view.map(_ + 1).filter(_ > 2).toList, Option(n).filter(_ > 3).map(_ + 1).getOrElse(-1))

  def main(args: Array[String]): Unit = {
    println(counts(5))
    println(rounds(4))
    println((1 to 4).map(handled))
    println((choose(true), choose(false)))
    val late = new Late("x")
    println((late.seen, late.name, new Late("y").seen))
    println((-2 to 3).map(n => new Branches(n).sum))
    println((new Second(4).y, new Second(4, 9).y, new Second(5).x))
    println((new Registered(1).id, new Registered(2).id, registry.map(_.id)))
    println((total(build(10, null)), locked(7)))
    val same = new Counter(1)
    println((same == same, same eq keep(same), new Counter(1) eq new Counter(1), new Counter(2) eq null, (same: Any).isInstanceOf[Counter]))
    iterators(5).foreach(println)
    println(try { val c: Counter = keep(null).asInstanceOf[Counter]; c.n } catch { case e: NullPointerException => "npe" })
  }
}
