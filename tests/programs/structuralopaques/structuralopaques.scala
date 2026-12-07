import scala.reflect.Selectable.reflectiveSelectable

object Opq {
  opaque type O = String
  opaque type N = Int
  opaque type L <: AnyRef = List[Int]
  opaque type G[T] = List[T]
  class Holder {
    def f(o: O): String = o
    def n(x: N): Int = x + 1
    def l(x: L): Int = x.length
    def g(x: G[String]): String = x.mkString(",")
    def back(s: String): O = s + "!"
    def two(a: O)(b: N): String = a + b
  }
  def mk: O = "s"
  def mkN: N = 41
  def mkL: L = List(1, 2)
  def mkG: G[String] = List("a", "b")
}

class Plain {
  def int(i: Int): Int = i * 2
}

object structuralopaques {
  def main(args: Array[String]): Unit = {
    val h: {
      def f(o: Opq.O): String
      def n(x: Opq.N): Int
      def l(x: Opq.L): Int
      def g(x: Opq.G[String]): String
      def back(s: String): Opq.O
      def two(a: Opq.O)(b: Opq.N): String
    } = new Opq.Holder
    println(h.f(Opq.mk))
    println(h.n(Opq.mkN))
    println(h.l(Opq.mkL))
    println(h.g(Opq.mkG))
    println(h.back("b"))
    println(h.two(Opq.mk)(Opq.mkN))

    val p: { def int(i: Int): Int } = new Plain
    println(p.int(21))
  }
}
