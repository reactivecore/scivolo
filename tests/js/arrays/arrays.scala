import scala.reflect.ClassTag

object Arr {
  def grid(n: Int): Array[Array[Int]] = Array.ofDim[Int](n, n)
  def nested(n: Int): Array[Array[String]] = new Array[Array[String]](n)
  def first[T](a: Array[T]): T = a(0)
  def setFirst[T](a: Array[T], x: T): Unit = a(0) = x
  def len[T](a: Array[T]): Int = a.length
  def make[T: ClassTag](x: T): Array[T] = Array(x, x)
  def seq(xs: Int*): Int = xs.sum
  def bounded[T <: AnyRef](a: Array[T]): T = a(0)

  def main(args: Array[String]): Unit = {
    val g = grid(3)
    g(1)(2) = 5
    println(g(1)(2) + g.length)
    println(nested(2).length)
    println(first(Array(1, 2)))
    val s = Array("a", "b")
    setFirst(s, "z")
    println(s(0) + len(s))
    println(make("q").length)
    println(seq(1, 2, 3))
    println(bounded(Array("x")))
  }
}
