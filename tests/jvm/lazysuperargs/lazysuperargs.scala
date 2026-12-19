/** Lazy values in arguments of superclass constructors of anonymous classes. */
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
  }
}
