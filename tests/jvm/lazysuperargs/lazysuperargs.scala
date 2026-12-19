/** Lazy values in arguments of constructor calls: superclasses of anonymous classes, `this`, and top-level classes. */
object lazysuperargs {
  class Base(val n: Int) { def f(x: Int): Int = x + n }
  trait A extends Base { override def f(x: Int): Int = super.f(x * 2) }
  class Two[T](val x: T, val y: () => T)

  def over(a: Int): Base = new Base({ lazy val x = a + 1; x + x }) { override def f(n: Int) = n - super.f(n) }
  def mixed(a: Int): Base = new Base({ lazy val x = a; if (a > 2) a else x + 1 }) with A
  def unused(a: Int): Base = new Base({ lazy val x: Int = sys.error("forced"); if (a > 100) x else 4 }) with A
  def inLazy(a: Int): Base = { lazy val b: Base = new Base({ lazy val x = { println("x"); a }; x + x }) with A; b }
  def generic[T](t: T): Two[T] = new Two[T]({ lazy val x = t; x }, { lazy val y = t; () => y }) {}
  def captured(a: Int): Base = { var v = a; new Base({ lazy val x = { v += 1; v }; x + v }) with A }

  def main(args: Array[String]): Unit = {
    println(over(1).f(1)); println(mixed(1).f(2)); println(mixed(5).f(2)); println(unused(1).f(1)); println(inLazy(3).f(1))
    val g = generic("t"); println(g.x + g.y()); println(captured(3).n)
    println(new ThisMatch(3, ()).get); println(new ThisMatch("x", ()).get); println(new ThisMatch("42").get); println(new ThisMatch("a").get)
    println(new ThisVarargs("abc").get); println(new ThisVarargs(List(4)).get); println(new ThisVarargs(Array(7, 8), 0).get)
    println(new SuperMatch(4).n); println(new SuperMatch("abc").n); println(new SuperVarargs(5).get)
    val any: Any = 6; println((new Base(any match { case i: Int => lazy val q = i; q + q; case _ => 0 }) with A).n)
    println((new ThisVarargs(1, { lazy val x = 4; x }) {}).get)
  }
}

class ThisMatch(a: Int) {
  def get = a
  def this(s: Any, u: Unit) = this(s match { case i: Int => lazy val q = i; q + q; case _ => 5 })
  def this(s: String) = this(try s.toInt catch { case e: NumberFormatException => lazy val q = e.getMessage.length; q + q })
}
class ThisVarargs(a: Int*) {
  def get = a.mkString(",")
  def this(s: String) = this({ println("1st"); 1 }, { lazy val q = s.length; println("2nd"); q }, { println("3rd"); 3 }, { def d = s.length + 1; d })
  def this(s: List[Int]) = this(s.map(x => x + 1).head, 2)
  def this(s: Array[Int], k: Int) = this({ lazy val q = s; q }*)
}
class SuperMatch(a: Any) extends lazysuperargs.Base(a match { case i: Int => lazy val q = i; q + q; case s: String => def q = s.length; q })
class SuperVarargs(a: Int) extends ThisVarargs({ lazy val x = a; x }, 2, List(a).map(_ * 2).head)
