import scala.compiletime.*

class V(val s: String)
class Q
class N(val n: String)
given nn: N = N("n")
class M(val n: String)
object M {
  implicit inline def fromInt(x: Int): DummyImplicit ?=> M = M("c0" + x + summonInline[N].n)
  implicit inline def fromString(x: String): N ?=> M = M("c1" + x + summonInline[N].n + summon[N].n)
}
class F(n: String) { def apply(i: Int): String = n + i; def update(i: Int, s: String): Unit = println(n + i + s) }
object O {
  inline def apply[T](x: T): T => String = summonFrom { case o: Ordering[T] => (t: T) => o.compare(t, x).toString }
}
class Host {
  given local: N = N("host")
  inline def f: Int => String = i => summonInline[N].n + i
  def inside: String = f(1)
}

/** Inline methods whose result, applied at the call, is a function they choose or build by an implicit search. */
object inlinefunctionresults {
  inline def c[T]: T => V = summonFrom {
    case o: Ordering[T] => (t: T) => new V("ord" + t)
    case _ => (t: T) => new V("none")
  }
  inline def d: Int => String = (i: Int) => summonInline[Ordering[Int]].compare(i, 2).toString
  inline def e(x: Int): Int => String = (i: Int) => summonInline[Ordering[Int]].compare(i, x).toString
  inline def poly: [A] => A => String = summonFrom { case o: Ordering[Int] => [A] => (a: A) => "p" + a }
  inline def mk: F = summonFrom { case o: Ordering[Int] => new F("F"); case _ => new F("G") }
  inline def ctx: Int ?=> String = summonFrom { case o: Ordering[Int] => "o" + summon[Int] }
  inline def two: Int => Int => Int = summonFrom { case o: Ordering[Int] => (a: Int) => (b: Int) => o.compare(a, b) }
  inline def g: Int => String = i => summonInline[N].n + i
  extension (x: Int) inline def ext: Int => String = summonFrom { case n: N => (y: Int) => n.n + x + y }
  def m(x: M): String = x.n

  def main(args: Array[String]): Unit = {
    println(c[Int](1).s)
    println(c[Int].apply(1).s)
    println(c[Q](new Q).s)
    println(d(3))
    println(e(1)(2))
    println(O[Int](5)(4))
    println(List(1, 2).map(c[Int]).map(_.s))
    println(d.andThen(_ + "x")(1))
    println(poly(1))
    println(mk(1))
    mk(2) = "u"
    println(two(1)(2))
    println(1.ext(2))
    println(new Host().inside)
    println(new Host().f(5))
    println(m(1))
    println(m("s"))
    locally {
      given Int = 7
      given N = N("inner")
      println(ctx)
      println(g(3))
      println(g(g(4).length))
      println(m(8))
      println(m("t"))
    }
  }
}
