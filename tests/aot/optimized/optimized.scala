/** What inlining and direct calls must keep: null receivers, handlers, results of every kind and
  * the order of effects.
  */
class Box(val value: Int) {
  def get: Int = value
  def constant: Int = 7
  def self: Box = this
}

trait Shape { def area: Int; def name: String = "shape" }
final class Square(side: Int) extends Shape { def area: Int = side * side }
final class Strip(length: Int) extends Shape {
  def area: Int = length
  override def name: String = "strip"
}

/** The only class of its trait. */
trait Single { def twice(n: Int): Int }
class Only extends Single { def twice(n: Int): Int = n * 2 }

class Base { val seen: String = describe; def describe: String = "base" }
class Derived(text: String) extends Base { override def describe: String = "derived " + text }

object optimized {
  def npe(body: => Any): String =
    try body.toString
    catch { case _: NullPointerException => "NullPointerException" }

  def fail(n: Int): Int = throw new IllegalStateException("fail " + n)
  def positive(n: Int): Int = if (n > 0) n else fail(n)

  /** Handles what its callee throws, but not what its handler throws. */
  def handled(n: Int): Int =
    try positive(n)
    catch { case e: IllegalStateException => if (n < -1) throw new RuntimeException(e.getMessage) else 0 }

  def unit(log: StringBuilder): Unit = log.append("u")
  def any(x: Any): Any = x
  def nothing: Nothing = throw new UnsupportedOperationException("nothing")

  @scala.annotation.tailrec
  def gcd(a: Int, b: Int): Int = if (b == 0) a else gcd(b, a % b)

  def even(n: Int): Boolean = if (n == 0) true else odd(n - 1)
  def odd(n: Int): Boolean = if (n == 0) false else even(n - 1)

  def applied(n: Int, f: Int => Int): Int = { var i = 0; var s = 0; while (i < n) { s += f(i); i += 1 }; s }

  def effect(log: StringBuilder, s: String, n: Int): Int = { log.append(s); n }
  def second(a: Int, b: Int): Int = b

  def main(args: Array[String]): Unit = {
    val none: Box = if (args.length > 5) new Box(1) else null
    println(npe(none.get) + " " + npe(none.constant) + " " + npe(none.self))
    val noSingle: Single = if (args.length > 5) new Only else null
    println(npe(noSingle.twice(1)) + " " + new Only().twice(21))

    val shapes = List[Shape](new Square(3), new Strip(4))
    println(shapes.map(s => s.name + s.area).mkString(" "))
    println(new Derived("text").seen)

    println(handled(5) + " " + handled(-1))
    println(try handled(-2) catch { case e: RuntimeException => e.getClass.getName + " " + e.getMessage })
    println(try { positive(-3); "none" } catch { case e: IllegalStateException => e.getMessage } finally println("finally"))

    val log = new StringBuilder
    println(any(unit(log)).toString + " " + log)
    println(try any(nothing) catch { case e: UnsupportedOperationException => e.getMessage })

    println(gcd(48, 36) + " " + even(10) + " " + odd(10))
    var captured = 0
    println(applied(5, i => { captured += i; i * i }) + " " + captured)

    println(second(effect(log, "a", 1), effect(log, "b", 2)) + " " + log)
    println(any('c').toString + any(1.5f) + any(2L) + any(null))
  }
}
