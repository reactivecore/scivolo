// Lambdas and local methods in methods of local traits that pass captured values on (#1133).
object traitfunctions {
  def lambda(a: Int): Int = {
    trait Q { def m(l: List[Int]) = l.map { i => class X { def h = a + i }; new X().h }.sum }
    class K extends Q
    new K().m(List(1, 2))
  }

  def localMethod(a: Int): Int = {
    def f(i: Int): Int = i * 10 + a
    trait Q { def m(b: Int) = { def g(y: Int): Int = f(y) + b; g(2) } }
    class K extends Q
    new K().m(1)
  }

  def order(a: Int, z: Int, w: Int): String = {
    def f(i: Int): String = s"f$w-$a-$i"
    def h(i: Int): String = s"h$z-${f(i)}"
    trait Q {
      def m(b: Int, c: Int): String = {
        def g(y: Int): String = s"g$c-${h(y)}-$a-$b"
        def k(y: Int): String = s"k$z-${g(y)}-$w-$c"
        List(1, 2).map { i => class X(p: Int) { def r = s"$b-${k(p)}-$i-$w-${f(i)}-$z-$a" }; new X(i + 1).r }.mkString(";")
      }
    }
    class K extends Q
    new K().m(5, 6)
  }

  def variable(a: Int, z: Int): String = {
    var v = a
    def later(x: => String): String = { v += 100; x + x }
    def f(i: Int): String = { v += i; s"f$z-$v-$i" }
    trait Q {
      def m(b: Int)(d: Int = b * z): String = {
        def g(y: => Int): String = later { v += 1; s"g$v-$z-$y-$d-${f(b)}" }
        g { v += 10; v } + List(1, 2).map { i => class X { def r(): String = { v += i; s"$i-$v-${f(d)}" } }; new X().r() }.mkString(";")
      }
    }
    class K extends Q
    new K().m(5)() + v
  }

  def recursive(a: Int): Int = {
    def f(i: Int): Int = if i == 0 then a else g(i - 1)
    def g(i: Int): Int = if i == 0 then a * 2 else f(i - 1)
    trait Q {
      def m(b: Int): Int = {
        def h(i: Int): Int = if i == 0 then f(b) else k(i - 1)
        def k(i: Int): Int = h(i) + g(b)
        h(3)
      }
    }
    class K extends Q
    new K().m(3)
  }

  def lazyValue(a: Int): Int = {
    lazy val late: Int = a * 3
    trait Q { def m(b: Int): Int = List(1).map { i => class X { def h = late + i + b }; new X().h }.sum }
    class K extends Q
    new K().m(1)
  }

  def traitInMethod(a: Int, z: Int): String = {
    def f(i: Int): String = s"f$z-$a-$i"
    trait Q {
      def m(b: Int): String = {
        trait R {
          def n(c: Int): String = {
            def g(y: Int): String = s"g$c-${f(y)}-$b-$a"
            List(1, 2).map { i => class X { def r = s"$b-${g(i)}-$z-${f(c)}-$a" }; new X().r }.mkString(";")
          }
        }
        class L extends R
        new L().n(7) + List(3).map(j => s"|$z-$j-$b-${f(j)}").mkString
      }
    }
    class K extends Q
    new K().m(5)
  }

  def memberTraits(a: Int, z: Int): String = {
    def f(i: Int): String = s"f$z-$a-$i"
    trait Q {
      val q: Int = z * 10
      trait R {
        trait S {
          def n(c: Int): String = {
            def g(y: Int): String = s"g$z-${f(y)}-$c-$a-$q"
            List(1).map(i => s"$a-${g(i)}-$z-$q").mkString
          }
        }
        class T extends S
      }
      class L extends R
      class C { trait U { def n(c: Int): String = List(1).map(i => s"$a-$i-$z-$c").mkString }; class V extends U }
    }
    class K extends Q
    val k = new K()
    val r = new k.L()
    val c = new k.C()
    new r.T().n(5) + new c.V().n(6)
  }

  def initializers(a: Int, z: Int): String = {
    def f(i: Int): String = s"f$z-$a-$i"
    trait Q {
      val x: String = { def g(i: Int): String = { def h(j: Int): String = s"h$j-${f(j)}-$z"; h(i) + a }; g(1) }
      var y: String = ""
      y = List(1, 2).map(i => s"$i-$z-$x-${f(i)}").mkString(";")
      def m(b: Int): String = List(1).map(i => s"${f(i)}-$b-$x").mkString
      val w: String = List(3).map(i => m(i) + f(i)).mkString
    }
    class K extends Q
    val k = new K()
    s"${k.x}|${k.y}|${k.w}"
  }

  def main(args: Array[String]): Unit = {
    println(lambda(4))
    println(localMethod(4))
    println(order(1, 2, 3))
    println(variable(1, 2))
    println(recursive(4))
    println(lazyValue(4))
    println(traitInMethod(1, 2))
    println(memberTraits(1, 2))
    println(initializers(1, 2))
  }
}
