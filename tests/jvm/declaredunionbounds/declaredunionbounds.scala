/** Type parameters with a union as declared lower bound, inferred from calls (#1579). */
object Sh { inline def t[T](x: T): String = scala.compiletime.summonInline[Nm[T]].s }
class Nm[T](val s: String)
object Nm { given a: Nm[A]("A"); given b: Nm[B]("B"); given ab: Nm[A | B]("A|B"); given aab: Nm[A & B]("A&B"); given d: Nm[D]("D"); given e: Nm[X & Y]("X&Y"); given abe: Nm[A | B | E]("A|B|E"); given abi: Nm[Set[A | B]]("Set A|B"); given ca: Nm[Set[A]]("Set A"); given cx: Nm[Set[X & Y]]("Set X&Y"); given cx2: Nm[Set[B]]("Set B") }
trait X; trait Y; class A extends X, Y; class B extends X, Y; class D extends A; class E extends X, Y
type P = A | B
type P3 = A | B | E
extension [S](xs: List[S]) { def has[S1 >: S](x: S1)(using n: Nm[S1]): String = n.s }
class L[+S] { def h[S1 >: S](x: S1)(using n: Nm[S1]): String = n.s; def h0[S1 >: S](using n: Nm[S1]): String = n.s; def st[S1 >: S](using n: Nm[S1]): Nm[S1] = n }
def ps: List[P] = List(new A)
def lp: L[P] = L()
def m[S, S1 >: P](x: S1)(using n: Nm[S1]): String = n.s
def m2[S, S1 >: A | B](x: S1)(using n: Nm[S1]): String = n.s
def m3[S, S1 >: A | S](s: S, x: S1)(using n: Nm[S1]): String = n.s
def m4[S, S1 >: A | B | S](s: S, x: S1)(using n: Nm[S1]): String = n.s
def m5[S, S1 >: S | A | B](s: S, x: S1)(using n: Nm[S1]): String = n.s
class Co[+S]
def passed[S, T >: Co[S], U >: A | T](x: U, s: S): List[U] = List(x)
def ps2: List[X] = Nil
def nm(p: Any)(using Int): P = new A
given Int = 1
def pm(x: X): P = new A
def ad: List[D] = List(new D)
@main def declaredunionbounds(): Unit =
  println(ps.has(new A))
  println(ps.has(new D))
  println(lp.h(new A))
  println(lp.h(new D))
  println(m4(new B, new A))
  println(m4(new B, new D))
  println(m4(new E, new D))
  println(m5(new E, new A))
  println(m5(new D, new A))
  println(m4(null: P, new E))
  val qs = ps2.map(pm)
  println(qs.has(new A))
  println(qs.has(new D))
  println(qs.has(new E))
  println(ad.map(pm).has(new E))
  println(ad.map(x => pm(x)).has(new D))
  println(m(new A))
  println(m(new D))
  println(m2(new A))
  println(m2(new D))
  println(m3(new B, new A))
  println(m3(new B, new D))
  lazy val ex = ps.map(nm).toSet
  println(Sh.t(ex))
  lazy val ey = List(ps).map(_.head).toSet
  println(Sh.t(ey))
  println(Sh.t(ps.toSet))
  println(Sh.t(ps.map(x => x).toSet))
  println(passed("a", new D))
