/** Lambdas, local methods, lazy values and classes in trait arguments of local and anonymous classes. */
object traitarglambdas {
  trait Tr(val m: Int) { override def toString = "Tr" + m }
  trait Fn(f: Int => Int, n: Int) extends Tr { override def toString = "Fn" + f(n) + m }
  trait U(val u: Int)
  class Base(val n: Int)
  class Outer(k: Int) { def make(a: Int): Tr = new Tr(List(1).map(x => x + a + k).head) {} }

  def plain(a: Int): Tr = new Tr(List(a).map(x => x + 1).head) {}
  def capture(a: Int): Tr = new Tr(List(1).map(x => x + a).head) {}
  def local(a: Int): Tr = { class C(b: Int) extends Tr(List(1).map(x => x + a + b).head); new C(3) }
  def variable(a: Int): Tr = { var v = a; v += 1; new Tr(List(1).map(x => x + v).head) { override def toString = v.toString } }
  def both(a: Int): Tr = new Base(List(a).map(_ + 1).head) with Tr(List(a).map(x => x + a).head) { override def toString = List(a).map(_ + m + n).toString }
  def method(a: Int): Tr = new Tr({ def d(n: Int): Int = if (n == 0) a else d(n - 1); d(2) }) {}
  def lazyValue(a: Int): Tr = new Tr({ lazy val x = a; x + x }) {}
  def classes(a: Int): Tr = new Tr({ val o = new Object { override def toString = "o" + a }; def k(n: Int) = n + a; k(o.toString.length) }) {}
  def function(a: Int): Tr = new Tr(a) with Fn(x => x + a, List(a).map(y => y * 2).head) {}
  def calling(a: Int): Tr = { val b = a + 1; def h(n: Int) = n + b; new Tr(List(1).map(x => h(x)).head) {} }
  def inLocal(a: Int): Tr = { val b = a + 1; class In { def mk: Tr = new Tr(List(1).map(x => x + b).head) {} }; new In().mk }
  def two(a: Int): Tr = { val r = new Tr(List(1).map(x => x + a).head) with U(List(2).map(x => x * a).head) {}; println(r.u); r }
  def generic[T](a: T): Tr = new Tr(List(a).map(x => x.toString.length).head) {}
  def module(a: Int): Tr = { object O extends Tr(List(1).map(x => x + a).head); O }
  def byName(a: => Int): Tr = new Tr(List(1).map(x => x + a).head) { val q = List(a).map(y => y + m); override def toString = q.toString }

  def main(args: Array[String]): Unit =
    for (f <- List[Int => Tr](plain, capture, local, variable, both, method, lazyValue, classes, function, calling, inLocal, two, generic(_), module, n => byName(n), new Outer(10).make(_)))
      println(s"${f(4)} ${f(5).m}")
}
