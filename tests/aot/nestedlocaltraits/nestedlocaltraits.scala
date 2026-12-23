// Local traits whose methods hold local classes and traits that use the enclosing instance, call
// local methods lifted into an enclosing local trait, or create sibling local classes; each once
// through a second class mixing in the outer trait, with another enclosing instance (#1139).

object nestedlocaltraits {
  class H1(p: Int) {
    def m: Int = {
      trait Q { def n: Int = { trait R { def x: Int = p }; class K extends R; new K().x } }
      class L extends Q
      class L2 extends Q { def twice: Int = 2 * n }
      new L().n + new L2().twice
    }
  }

  def h2(b: Int): Int = {
    trait Q { def n: Int = { class K { def v: Int = b }; trait R { def x: Int = new K().v }; class L extends R; new L().x } }
    class M extends Q
    class M2 extends Q { def twice: Int = 2 * n }
    new M().n + new M2().twice
  }

  class H2C(p: Int) {
    def t(b: Int): Int = {
      class K { def v: Int = b + p }
      trait R { def x: Int = new K().v }
      class L extends R
      class L2 extends R { def twice: Int = 2 * x }
      new L().x + new L2().twice
    }
  }

  class V3(p: Int) {
    def m: Int = {
      trait Q { def n: Int = { class K { def x: Int = p }; new K().x } }
      class L extends Q
      class L2 extends Q { def twice: Int = 2 * n }
      new L().n + new L2().twice
    }
  }

  class W11(p: Int) {
    def m: Int = {
      trait Q { def n: Int = { trait R { def x: Int = 1 }; class K extends R { def y: Int = p + x }; new K().y } }
      class L extends Q
      class L2 extends Q { def twice: Int = 2 * n }
      new L().n + new L2().twice
    }
  }

  def r4(a: Int): Int = {
    trait Q {
      def m(c: Int): Int = {
        def h(i: Int): Int = i * a + c
        trait R {
          def n(e: Int): Int = { def k(i: Int): Int = h(i) + e; trait S { def o(x: Int): Int = k(x) }; class T extends S; new T().o(7) }
        }
        class U extends R
        class U2 extends R { def twice(e: Int): Int = 2 * n(e) }
        new U().n(2) + new U2().twice(4)
      }
    }
    class V extends Q
    class V2 extends Q
    new V().m(3) + new V2().m(5)
  }

  def w7(a: Int): Int = {
    trait Q {
      def m(c: Int): Int = {
        def h(i: Int): Int = i * a + c
        trait R {
          def n(e: Int): Int = { def k(i: Int): Int = h(i) + e; class T { def o(x: Int): Int = k(x) }; new T().o(7) }
        }
        class U extends R
        class U2 extends R { def twice(e: Int): Int = 2 * n(e) }
        new U().n(2) + new U2().twice(4)
      }
    }
    class V extends Q
    class V2 extends Q
    new V().m(3) + new V2().m(5)
  }

  def w13(a: Int): Int = {
    trait Q {
      def m(c: Int): Int = {
        def h(i: Int): Int = i * a + c
        trait R {
          def n(e: Int): Int = { class T { def o(x: Int): Int = h(x) + e }; new T().o(7) }
        }
        class U extends R
        class U2 extends R { def twice(e: Int): Int = 2 * n(e) }
        new U().n(2) + new U2().twice(4)
      }
    }
    class V extends Q
    class V2 extends Q
    new V().m(3) + new V2().m(5)
  }

  def main(args: Array[String]): Unit = {
    println(s"H1 ${new H1(3).m} ${new H1(5).m}")
    println(s"H2 ${h2(3)} ${h2(4)}")
    println(s"V1 ${new H2C(3).t(4)} ${new H2C(5).t(6)}")
    println(s"V3 ${new V3(3).m} ${new V3(5).m}")
    println(s"W11 ${new W11(3).m} ${new W11(5).m}")
    println(s"R4 ${r4(1)} ${r4(2)}")
    println(s"W7 ${w7(1)} ${w7(2)}")
    println(s"W13 ${w13(1)} ${w13(2)}")
  }
}
