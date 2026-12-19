import scala.annotation.static
import scala.scalanative.annotation.alwaysinline

final class Point(var x: Int, val name: String)
class Base { var count: Int = 3; val seen = new Array[Boolean](2) }

/** Constructors that only fill objects of their own. */
object Cache { val numbers = new Array[Integer](4); val origin = new Point(5, "origin"); var hits: Long = 7L }
object Derived extends Base { val more = new Array[String](1) }
object Wide { val many = new Array[Byte](100000) }

/** Constructors whose effects show when they run. */
object Loud { println("Loud constructed"); val one = new Point(1, "loud") }
object Failing { val array = new Array[Int](early.negative); val never = new Point(0, "never") }
object Linked { val point: Point = Cache.origin }
object Copied { val before: Int = Cache.origin.x }

class Statics
object Statics { @static val sum: Int = { Cache.hits += 1; Cache.origin.x + Derived.count } }

/** Modules that a release build constructs before the program, and variables of inlined methods. */
object early {
  var negative: Int = -1

  def number(i: Int): Integer = {
    if (Cache.numbers(i) == null) Cache.numbers(i) = Integer.valueOf(1000 + i)
    Cache.numbers(i)
  }

  @alwaysinline def count(n: Int, stop: Int => Boolean): Int = {
    var i = 0
    var last: String = null
    while (i < n && !stop(i)) { last = if (last == null) "x" else last + "x"; i += 1 }
    if (last == null) -1 else last.length
  }
  @alwaysinline def guarded(n: Int): Int = {
    var step = 0
    try { step = 1; if (n > 1) throw new IllegalStateException; step = 2 }
    catch { case _: IllegalStateException => step += 10 }
    finally step += 100
    step
  }

  def main(args: Array[String]): Unit = {
    println((Statics.sum, Cache.hits))
    Cache.origin.x = 9
    println((Copied.before, Linked.point eq Cache.origin, Linked.point.name))
    println((number(1) eq number(1), number(2), Cache.numbers(3)))
    Derived.count += 1
    Derived.seen(1) = true
    println((Derived.count, Derived.seen.toList, Derived.more.toList, Wide.many.length))
    println("before Loud")
    println(Loud.one.name)
    println(try Failing.never.name catch { case e: Throwable => e.getClass.getSimpleName })
    println((0 to 4).map(n => count(5, _ == n)))
    println((0 to 3).map(guarded))
    println(List[Any](true, false, 'c', 12, 12L).map(_.hashCode))
  }
}
