/** Type tests whose result follows from the static type and the classes with instances. */
object typetests {
  sealed trait Shape
  trait Round
  final case class Circle(r: Int) extends Shape with Round
  final case class Square(a: Int) extends Shape
  /** A class without instances. */
  final case class Never(n: Int) extends Shape
  class Base
  class Derived extends Base with Round
  trait Marked
  class Both extends Base with Marked

  @noinline def make(n: Int): Shape = if (n == 0) Circle(1) else if (n == 1) Square(2) else null
  @noinline def base(n: Int): Base = if (n == 0) new Derived else if (n == 1) new Both else if (n == 2) new Base else null
  @noinline def derived(n: Int): Derived = if (n == 0) new Derived else null

  @inline def kind(x: Any): String = x match {
    case null => "null"
    case _: java.lang.Number => x match {
      case _: java.lang.Long => "long"
      case _: java.lang.Double => "double"
      case _: java.lang.Float => "float"
      case _ => "number"
    }
    case _: Comparable[?] => "comparable"
    case _ => "object"
  }
  def boxes(n: Int): List[String] =
    List(kind(n), kind(n.toLong), kind(n.toDouble), kind(n.toFloat), kind(n.toByte), kind(n.toChar), kind(n == 0), kind(()), kind("s"), kind(null))
  def hashes(n: Int): List[Int] = {
    val (i, l, d, f, c, s): (Any, Any, Any, Any, Any, Any) = (n, n.toLong, n.toDouble, n + 0.5f, 'a', "ab")
    List(i.##, l.##, d.##, f.##, c.##, s.##, (n.toLong << 40).##)
  }
  def shape(s: Shape): String = s match {
    case Circle(r) => s"circle $r"
    case Square(a) => s"square $a"
    case Never(n) => s"never $n"
    case null => "null"
  }
  def tests(b: Base): List[Boolean] =
    List(b.isInstanceOf[Base], b.isInstanceOf[Derived], b.isInstanceOf[Round], b.isInstanceOf[Marked], b.isInstanceOf[Comparable[?]])
  /** Every instance of the static type passes, but null does not. */
  def sure(d: Derived): List[Boolean] =
    List(d.isInstanceOf[Base], d.isInstanceOf[Round], d.isInstanceOf[Marked], !d.isInstanceOf[Base])
  def arrays(xs: Any): List[Boolean] =
    List(xs.isInstanceOf[Array[Int]], xs.isInstanceOf[Array[AnyRef]], xs.isInstanceOf[Cloneable], xs.isInstanceOf[java.io.Serializable])
  /** Negated conditions, also one read again. */
  def negated(x: Any, n: Int): String = {
    val no = !x.isInstanceOf[String]
    val a = if (!(!no)) "other" else "string"
    val b = if (!(n > 1 || !(n < -1))) "low" else "high"
    var i = 0
    while (!(i >= n || !(i != 3))) i += 1
    s"$a $b $no $i"
  }

  def main(args: Array[String]): Unit = {
    println(boxes(args.length)); println(hashes(args.length + 7))
    println((0 to 2).map(n => shape(make(n))))
    println((0 to 3).map(n => tests(base(n))))
    println((0 to 1).map(n => sure(derived(n))))
    println(List(Array(1), Array("a"), "s", null).map(arrays))
    println(List("s" -> 0, 1 -> 5, (null, -2)).map(negated(_, _)))
  }
}
