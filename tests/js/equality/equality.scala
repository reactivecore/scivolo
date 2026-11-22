case class P(x: Int)

final class F(val x: Int) {
  override def equals(o: Any): Boolean = o match {
    case f: F => f.x == x
    case _    => false
  }
}

object Equality {
  def objs(a: Object, b: Object): Boolean = a == b
  def strs(a: String, b: String): Boolean = a != b
  def anys(a: Any, b: Any): Boolean = a == b
  def ps(a: P, b: P): Boolean = a == b
  def fs(a: F, b: F): Boolean = a != b
  def nul(a: P): Boolean = a == null
  def nnul(a: P): Boolean = null != a
  def ints(a: java.lang.Integer, b: java.lang.Integer): Boolean = a == b
  def dbls(a: java.lang.Double, b: java.lang.Double): Boolean = a == b
  def flts(a: java.lang.Float, b: java.lang.Float): Boolean = a != b
  def numChar(a: java.lang.Number, b: java.lang.Character): Boolean = (a: Any) == b
  def numObj(a: java.lang.Number, b: Object): Boolean = a == b
  def chars(a: java.lang.Character, b: java.lang.Character): Boolean = a == b
  def bools(a: java.lang.Boolean, b: Object): Boolean = a == b
  def comparable(a: Comparable[?], b: java.io.Serializable): Boolean = a == b
  def generic[T](a: T, b: T): Boolean = a == b
  def seqs(a: Seq[Int], b: List[Int]): Boolean = a == b

  def main(args: Array[String]): Unit = {
    println(objs(P(1), P(1)))
    println(strs("a", "b"))
    println(strs("a", "a"))
    println(anys(1, 1L))
    println(anys(1.0, 1))
    println(anys('a', 97))
    println(anys(null, null))
    println(ps(P(2), P(3)))
    println(ps(null, P(3)))
    println(ps(null, null))
    println(fs(new F(1), new F(1)))
    println(nul(null))
    println(nnul(P(1)))
    println(ints(3, 3))
    println(dbls(Double.NaN, Double.NaN))
    println(dbls(0.0, -0.0))
    println(flts(1.5f, 1.5f))
    println(numChar(65: java.lang.Integer, 'A'))
    println(numObj(1: java.lang.Integer, null))
    println(numObj(2: java.lang.Integer, 2L: java.lang.Long))
    println(chars('x', 'x'))
    println(bools(true, true: java.lang.Boolean))
    println(comparable("s", "s"))
    println(generic(Some(1), Some(1)))
    println(generic[Any](null, P(1)))
    println(seqs(Vector(1, 2), List(1, 2)))
  }
}
