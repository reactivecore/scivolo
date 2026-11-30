trait OuterTypeTestsProbe { def t: Boolean }

class OuterTypeTestsOuter {
  object O
  val v: AnyRef = new Object
  class Inner(val probe: Any) {
    println(probe.isInstanceOf[v.type])
    def this() = { this(0); println(probe.isInstanceOf[O.type]) }
    def t(x: Any) = x.isInstanceOf[O.type]
    def tv(x: Any) = x.isInstanceOf[v.type]
    def self(x: Any) = x.isInstanceOf[OuterTypeTestsOuter.this.type]
    lazy val lz = probe.isInstanceOf[v.type]
    val f: Any => Boolean = x => x.isInstanceOf[O.type]
    def g(x: Any): Any => Boolean = y => y.isInstanceOf[v.type] && x.isInstanceOf[O.type]
    def anon(x: Any) = new OuterTypeTestsProbe { def t = x.isInstanceOf[v.type] }.t
    class Deep {
      def t(x: Any) = x.isInstanceOf[O.type]
      def tv(x: Any) = x.isInstanceOf[v.type]
      class Deeper {
        def tv(x: Any) = x.isInstanceOf[v.type]
        def p(x: Any) = x.isInstanceOf[P.type]
      }
    }
    object P {
      def own(x: Any) = x.isInstanceOf[P.type]
      def t(x: Any) = x.isInstanceOf[O.type]
      def tv(x: Any) = x.isInstanceOf[v.type]
    }
    def local(x: Any) = {
      class L {
        object Q { def t = x.isInstanceOf[v.type] }
        def p = x.isInstanceOf[P.type]
      }
      val l = new L
      (l.Q.t, l.p)
    }
    trait U {
      def t(x: Any) = x.isInstanceOf[v.type]
      def p(x: Any) = x.isInstanceOf[P.type]
    }
  }
  trait T {
    def tv(x: Any) = x.isInstanceOf[v.type]
    def t(x: Any) = x.isInstanceOf[O.type]
  }
}

object outertypetests {
  def main(args: Array[String]): Unit = {
    val o = new OuterTypeTestsOuter
    val other = new OuterTypeTestsOuter
    val i = new o.Inner(o.v)
    val j = new other.Inner(o.v)
    val k = new o.Inner()
    println(s"${i.t(o.O)} ${i.t(other.O)} ${i.t(1)} ${i.tv(o.v)} ${i.tv(other.v)} ${i.tv(null)}")
    println(s"${i.self(o)} ${i.self(other)} ${i.lz} ${j.lz} ${i.f(o.O)} ${i.f(other.O)}")
    println(s"${i.g(o.O)(o.v)} ${i.g(o.O)(other.v)} ${i.g(other.O)(o.v)} ${i.anon(o.v)} ${i.anon(other.v)}")
    val d = new i.Deep
    println(s"${d.t(o.O)} ${d.t(other.O)} ${d.tv(o.v)} ${d.tv(other.v)}")
    val dd = new d.Deeper
    println(s"${dd.tv(o.v)} ${dd.tv(other.v)} ${dd.p(i.P)} ${dd.p(k.P)}")
    println(s"${i.P.own(i.P)} ${i.P.own(k.P)} ${i.P.t(o.O)} ${i.P.t(other.O)} ${i.P.tv(o.v)} ${i.P.tv(other.v)}")
    println(s"${i.local(o.v)} ${i.local(i.P)} ${i.local(k.P)}")
    val u = new i.U {}
    println(s"${u.t(o.v)} ${u.t(other.v)} ${u.p(i.P)} ${u.p(k.P)}")
    val t = new o.T {}
    println(s"${t.tv(o.v)} ${t.tv(other.v)} ${t.t(o.O)} ${t.t(other.O)}")
  }
}
