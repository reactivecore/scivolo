case class Q(a: Int, b: String)

object Hashes {
  def any(x: Any): Int = x.##
  def str(s: String): Int = s.##
  def long(l: Long): Int = l.##
  def double(d: Double): Int = d.##
  def float(f: Float): Int = f.##
  def int(i: Int): Int = i.##
  def boxed(l: java.lang.Long): Int = l.##
  def q(x: Q): Int = x.##

  def main(args: Array[String]): Unit = {
    println(any(null))
    println(any(1L) == any(1))
    println(any(1.0) == any(1))
    println(str("abc"))
    println(long(1L << 40))
    println(double(1.5))
    println(double(2.0) == int(2))
    println(float(2.5f))
    println(int(-7))
    println(boxed(3L))
    println(q(Q(1, "x")) == q(Q(1, "x")))
  }
}
