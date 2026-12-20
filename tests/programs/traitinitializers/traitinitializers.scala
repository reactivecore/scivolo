// Lambdas and local methods in the initializers of local traits that create classes using values of the
// enclosing method (#1137).
object traitinitializers {
  def one(a: Int, b: Int): String = {
    def f(i: Int): Int = i * 10 + a
    trait Q {
      val t: Int = List(1).map(i => { class X { def h = a + i }; new X().h + f(b) }).sum
      val s: String = { def g(n: Int): String = { class Y(m: Int) { def y = s"$a$b$m$n" }; new Y(n).y }; g(3) }
      println(List(1, 2).map(i => List(i).map { j => class Z { def z = b + i + j }; new Z().z }.sum))
      trait R { val r = List(1).map { i => class W { def w = a * b + i + t }; new W().w } }
      println(List(1).map(i => { class V { def v = b + i }; new V().v }).sum)
      def mk = new R {}
    }
    class K(x: Int) extends Q { def this() = this(b) }
    val k = new K()
    s"${k.t} ${k.s} ${k.mk.r}"
  }
  def main(args: Array[String]): Unit = println(one(4, 5))
}
