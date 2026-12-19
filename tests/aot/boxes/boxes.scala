/** Boxed primitives, casts and type tests that an earlier one on the same path decides. */
trait Shape { def area: Int }
class Square(val side: Int) extends Shape { def area: Int = side * side }
class Cube(side: Int) extends Square(side) { override def area: Int = 6 * side * side }
class Circle(val r: Int) extends Shape { def area: Int = 3 * r * r }
final class Cell(var next: Cell, val n: Int)

object Late { println("Late constructed"); def value: Int = 7 }

object boxes {
  @inline def id[T](x: T): T = x
  @inline def twice[T](x: T, f: T => T): T = f(f(x))
  @inline def unbox[T](x: Any): T = x.asInstanceOf[T]
  @noinline def opaque(x: Any): Any = x

  def name(f: => Any): String = try String.valueOf(f) catch { case e: Throwable => e.getClass.getSimpleName }

  /** Each primitive through a box and back. */
  def roundTrips(i: Int): String = List(
    id[Any](i % 2 == 0).asInstanceOf[Boolean], id[Any](('a' + i).toChar).asInstanceOf[Char],
    id[Any](i.toByte).asInstanceOf[Byte], id[Any](i.toShort).asInstanceOf[Short], id[Any](i).asInstanceOf[Int],
    id[Any](i.toLong << 40).asInstanceOf[Long], id[Any](i / 3f).asInstanceOf[Float], id[Any](i / 3d).asInstanceOf[Double]
  ).mkString(" ")

  /** Casts that fail, and null as a primitive. */
  def wrong(i: Int): List[String] = List(
    name(id[Any](i).asInstanceOf[Long]), name(id[Any](i.toChar).asInstanceOf[Int]), name(unbox[Int](null) + 1),
    name(id[Any](i).asInstanceOf[String].length), name((id[Any](i): Any).asInstanceOf[Number].longValue + 1),
    name(opaque("s").asInstanceOf[Int]), name(opaque(null).asInstanceOf[Integer].intValue))

  def describe(x: Any): String = x match {
    case n: Int if n > 1000 => "big " + n
    case n: Int => "int " + n
    case c: Cube => "cube " + c.area + " " + c.side
    case s: Square => "square " + s.side
    case s: Shape => "shape " + s.area + " " + s.isInstanceOf[Circle]
    case null => "null"
    case _ => "other"
  }

  /** Null checks in a loop that moves on to null, and in handlers. */
  def walk(c: Cell): String = {
    var at = c; var sum = 0
    while (at.next != null) { sum += at.n; at = at.next }
    val last = at.n
    at = at.next
    sum + " " + last + " " + (try at.n catch { case _: NullPointerException => -1 })
  }
  def handled(s: Square, n: Int): String = {
    var out = ""
    try { if (n == 0) throw new IllegalStateException; out += s.side; out += s.area }
    catch { case _: IllegalStateException => out += (try s.side catch { case _: NullPointerException => "null" }) }
    out
  }

  /** The module is constructed on one of two ways to its second use. */
  def module(first: Boolean): Int = { val a = if (first) Late.value else 0; a + { println("then"); Late.value } }

  def main(args: Array[String]): Unit = {
    for (i <- 0 to 3) println(roundTrips(i * 45))
    println(wrong(5))
    println((twice[Int](5, _ + 1000), twice[Double](1.5, _ / 0), twice[Double](0.0, -_ * Double.NaN).isNaN))
    val (a: Any, b: Any, c: Any, d: Any) = (127, 127, 1 / -0.0, id[Any](-0.0)): @unchecked
    println((a.asInstanceOf[AnyRef] eq b.asInstanceOf[AnyRef], c, d, d == 0.0, d.equals(0.0)))
    println(Seq(1, 2000, 2L, new Cube(2), new Square(3), new Circle(1), null, "x").map(describe))
    println(walk(new Cell(new Cell(new Cell(null, 3), 2), 1)) + " " + name(walk(null)))
    println(List(handled(new Cube(2), 1), handled(new Cube(2), 0), handled(null, 0), name(handled(null, 1))))
    println(module(false)); println(module(true))
    var sum = 0L; var i = 0
    while (i < 1000) { sum += twice[Long](i, _ * 3); i += 1 }
    println(sum)
    println(name(opaque(Array(1)).asInstanceOf[Array[Long]]) + " " + name(opaque(new Circle(1)).asInstanceOf[Square]))
  }
}
