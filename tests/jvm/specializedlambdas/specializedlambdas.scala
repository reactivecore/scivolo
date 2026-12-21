/** Classes extending functions of primitives, whose `apply` has lambdas and local definitions. */
class Perm(private val mapping: Map[Int, Int]) extends (Int => Int) {
  override def apply(k: Int): Int = mapping.getOrElse(k, k)
}
class Nested(n: Int) extends ((Int, Int) => Int) {
  def apply(a: Int, b: Int): Int = {
    var sum = 0
    def add(x: Int): Unit = { sum += x * n }
    List(a, b).foreach { x => List(x, b).foreach(y => add(x + y + a)) }
    object Local { val v = a + n }
    class In(val c: Int) { def get: Int = c + b }
    sum + Local.v + new In(a).get
  }
}
class Caught extends (Int => Boolean) {
  def apply(i: Int): Boolean = {
    lazy val even = { val f = (x: Int) => x % 2 == 0; f(i) }
    try even && List(i).exists(x => 10 / x > 0) catch { case e: ArithmeticException => List(e).exists(_ => i == 0) }
  }
}
object specializedlambdas {
  def main(args: Array[String]): Unit = {
    val p = new Perm(Map(1 -> 2))
    println(p(1) + p(5)); println(List(1, 2).map(p))
    println(new Nested(3)(1, 2)); println(List(1, 2, 3).reduce(new Nested(1)))
    println(List(0, 1, 4, 20).map(new Caught)); println(new Caught()(4))
    println(new Perm(Map(3 -> 4)).andThen(new Perm(Map(4 -> 9)))(3))
  }
}
