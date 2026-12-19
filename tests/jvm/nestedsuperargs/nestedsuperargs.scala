/** Superclass arguments calling local methods, of classes in the constructors of local classes. */
object nestedsuperargs {
  class B(val n: Int) { def get: Int = n }

  def field(a: Int) = { class L { val t = { class X(k: Int) extends B({ def x(y: Int): Int = y + a; x(1) }) { def h = get + a }; new X(0).h } }; new L().t }
  def statement(a: Int) = { class L { { class X(k: Int) extends B({ def x(y: Int): Int = y + a; x(k) }); println(new X(2).get) } }; new L }
  def obj(a: Int) = { object L { val t = { class X extends B({ def x(y: Int): Int = y + a; x(1) }); new X().get } }; L.t }
  def deeper(a: Int) = { class L { val t = { class M { val u = { class X extends B({ def x(y: Int): Int = y + a; x(1) }); new X().get } }; new M().u } }; new L().t }
  def besides(a: Int) = { class L { val t = { def g(i: Int): Int = i + a; class X(k: Int) extends B(g(k)) { def h = g(1) }; new X(0).h + new X(2).get } }; new L().t }
  def several(a: Int) = { val b = a + 1; class L { val t = { class X(k: Int) extends B({ def x(y: Int): Int = y * a + b; x(k) }); new X(3).get } }; new L().t }
  def variable(a: Int) = { var b = a; class L { val t = { class X(k: Int) extends B({ def x(y: Int): Int = { b += 1; y + b }; x(k) }); new X(3).get } }; new L().t + b }
  def inLambda(a: Int) = { class L { val t = List(1, 2).map { i => class X extends B({ def x(y: Int): Int = y + a + i; x(1) }); new X().get }.sum }; new L().t }
  def anonymous(a: Int) = { class L { val t = new B({ def x(y: Int): Int = y + a; x(1) }) { override def get = super.get * a }.get }; new L().t }
  def lambda(a: Int) = { class L { val t = { class X extends B(List(1).map(_ + a).head); new X().get } }; new L().t }
  def inTrait(a: Int) = { trait L { val t = { class X extends B({ def x(y: Int): Int = y + a; x(1) }); new X().get } }; class K extends L; new K().t }
  def traitMethod(a: Int) = { trait L { def t = { def x(y: Int): Int = y + a; class X { def h = x(1) }; new X().h } }; class K extends L; new K().t }
  def secondary(a: Int) = { class L(b: String) { def this(n: Int) = { this("s"); class X extends B({ def x(y: Int): Int = y + a + n; x(1) }); println(new X().get) } }; new L(3) }

  def main(args: Array[String]): Unit = {
    println(field(4)); statement(4); println(obj(4)); println(deeper(4)); println(besides(4)); println(several(4))
    println(variable(4)); println(inLambda(4)); println(anonymous(4)); println(lambda(4)); secondary(4)
    println(inTrait(4)); println(traitMethod(5))
  }
}
