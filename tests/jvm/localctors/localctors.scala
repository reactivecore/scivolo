class LocalctorsOuter(base: Int) {
  def repeated(): Int = {
    class Repeated(xs: Int*) {
      def this(y: String, ys: String*) = this(y.length +: ys.map(_.length)*)
      def sum: Int = xs.sum + base
    }
    new Repeated("ab", "c").sum
  }

  def viaMethod(): Int = {
    val b = 10
    def g(x: Int) = x + b
    class C(val x: Int) {
      def this() = this(g(1))
    }
    new C().x
  }
}

object localctors {
  def main(args: Array[String]): Unit = {
    val a = 5
    val b = 10
    val c = "c"
    class O(val x: Int) {
      def show = s"$x $a"
      def this(x: Int, y: Int) = { this(x + y + b) }
      def this(s: String) = {
        this(s.length, a)
        println(c + s)
      }
      def twin = new O(1, 2)
    }
    println(new O(34, 78).x)
    println(new O("hey").show)
    println(new O(0).twin.x)
    class P[T](val t: T) {
      def this(t: T, n: Int) = {
        this(t)
        println(n + b)
      }
    }
    println(new P("p", 1).t)
    def f(k: Int) = {
      class Q(val q: Int) { def this() = this(k + a) }
      new Q().q
    }
    println(f(3))
    val outer = new LocalctorsOuter(100)
    println(outer.repeated())
    println(outer.viaMethod())
  }
}
