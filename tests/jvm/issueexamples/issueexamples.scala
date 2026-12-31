// The examples of the issues with these numbers.
package i1455 {
trait N[T] { def n: String }
trait Lo { given low: [T] => N[T] = new N[T] { def n = "low" } }
object N extends Lo { given bool: N[Boolean] = new N[Boolean] { def n = "Boolean" }; given opt: N[Option[Boolean]] = new N[Option[Boolean]] { def n = "Option" } }
class S { type St }
type W[T] = S { type St = T }
def of[T](t: T): W[T] = new S { type St = T }
def fq(s: S): (s.St => Int) = _ => 1
extension [A, B](f: A => B) def ext(using n: N[A]): String = n.n
def Main(): Unit = println(fq(of(true)).ext)
}

package i1456 {
trait N[T] { def n: String }
trait Lo { given low: [T] => N[T] = new N[T] { def n = "low" } }
object N extends Lo { given bool: N[Boolean] = new N[Boolean] { def n = "Boolean" } }
class S { type St }; type W[T] = S { type St = T }
def of[T](t: T): W[T] = new S { type St = T }
def fq(s: S): (s.St => Int) = _ => 1
def gf[A, B](f: A => B)(using n: N[A]): String = n.n
def Main(): Unit = println(gf(identity(fq(of(true)))))
}

package i1472 {
import scala.language.implicitConversions
class A1 { def r(x: Int, y: Int) = "A1.r" }
class B1 { def r(x: String, y: String) = "B1.r" }
given Conversion[A1, B1] = _ => B1()
object Main { def run(args: Array[String]): Unit = println(A1().r(x = "a", y = "b")) }
}

package i1472b {
class A1 { def foo(i: Int) = "A1" }
given ops: AnyRef with { extension (a: A1) def foo(s: String, t: Int = 5): String = "ops " + s + t }
def Main = {
  println(A1().foo("a"))
  println(A1().foo("a", 1))
  println(A1().foo(t = 2, s = "b"))
}
}

package i1473 {
import scala.language.implicitConversions
class A1 { def apply(i: Int) = "A1" }
class B1 { def apply(s: String) = "B1" }
class Src
object Chain { implicit def a(x: Src): A1 = A1(); implicit def b(x: A1): B1 = B1() }
def src(): Src = Src()
object Main { def run(args: Array[String]): Unit = { import Chain.*; println(src()("a")) } }
}

package i1475 {
trait N[T] { def n: String }
trait Lo { given low: [T] => N[T] = new N[T] { def n = "low" } }
object N extends Lo { given bool: N[Boolean] = new N[Boolean] { def n = "Boolean" }; given int: N[Int] = new N[Int] { def n = "Int" } }
class S { type St }
def of[T](t: T): W[T] = new S { type St = T }
def fq(s: S): (s.St => Int) = _ => 1
type W[T] = S { type St = T }
def g1[A, B](f: A => B)(using n: N[A]): String = n.n
object Main { def run(args: Array[String]): Unit = { val f = fq(of(true)); println(g1(f)) } }
}

package i1483 {
import scala.language.implicitConversions
trait N[T] { def n: String }
def mk[T](s: String): N[T] = new N[T] { def n = s }
class Q
object N { given nInt: N[Int] = mk("nInt"); given nQ: N[Q] = mk("nQ"); given nList: [A] => (e: N[A]) => N[List[A]] = mk("nList") }
class B1(val n: String) { def bar = n + ".bar" }
object Outer { extension [T](a: T)(using n: N[T]) def bar: String = "Outer(" + n.n + ")"
  object Inner { implicit def v(x: List[Int]): B1 = B1("Inner0"); def run: String = Nil.bar } }
def Main = println(Outer.Inner.run)
}

package i1487 {
class N[A](n: String) { override def toString = n }
class Mo[F[_]](n: String) { override def toString = n }
class St[A](val a: A) { def around(s: Boolean): String = "own" }
class Ops[F[_], A](val fa: F[A]):
  def around(using M: Mo[F])(a: A): String = s"$M"
implicit def toOps[F[_], A](fa: F[A]): Ops[F, A] = new Ops(fa)
given mSt: Mo[St]("mSt")
given nInt: N[Int]("nInt")
def m(): Unit = println(st.around(1))
val st: St[Int] = St(1)
}

package i1490a {
import scala.language.implicitConversions
class A { def par(i: Int) = "A" }
class B { def par(using n: DummyImplicit)(s: String) = "B" }
implicit def ab(a: A): B = B()
def Main = println(A().par("a"))
}

package i1490b {
import scala.language.implicitConversions
class S
class A { def apply(i: Int) = "A" }
class B { def apply(s: String) = "B" }
implicit def sa(s: S): A = A()
implicit def ab(a: A): B = B()
val s = S()
def Main = println(s("a"))
}

package i1490c {
import scala.language.implicitConversions
class Foo { def apply(s: String) = "Foo" }
class Bar { def apply(i: Int) = "Bar" }
implicit def fb(f: Foo): Bar = Bar()
class X { def u(using DummyImplicit): Foo = Foo() }
val x = X()
def Main = println(x.u(1))
}

package i1490d {
import scala.language.implicitConversions
class Foo { def apply(s: String) = "Foo" }
class Bar { def apply(i: Int) = "Bar" }
implicit def fb(f: Foo): Bar = Bar()
class X { def pp[A]: Foo = Foo() }
val x = X()
def Main = println(x.pp(1))
}

package i1490e {
import scala.language.implicitConversions
class Foo { def apply(s: String) = "Foo" }
class Bar { def apply(i: Int) = "Bar" }
implicit def fb(f: Foo): Bar = Bar()
class X { def foo: Foo = Foo(); def foo(b: Boolean) = "X" }
val x = X()
def Main = println(x.foo(1))
}

package i1490f {
import scala.language.implicitConversions
class Foo { def apply(s: String) = "Foo" }
class Bar { def apply(f: (Int, Int) => Int) = "Bar" }
implicit def fb(f: Foo): Bar = Bar()
class X { val v: Foo = Foo() }
val x = X()
def Main = println(x.v((a, b) => a))
}

package i1490g {
import scala.language.implicitConversions
class Foo { def apply(using DummyImplicit)(s: String) = "Foo" }
class X { def u(using DummyImplicit): Foo = Foo() }
val x = X()
def Main = println(x.u("a"))
}

package i1490h {
import scala.language.implicitConversions
class Foo { def apply(s: String) = "Foo"; def apply(l: List[Int]) = "Foo" }
class X { def o: Foo = Foo() }
class Y { def o(b: Boolean) = "Y" }
implicit def xy(x: X): Y = Y()
val x = X()
def Main = println(x.o(true))
}

package i1490i {
import scala.language.implicitConversions
class Miss
class Foo { def apply(using Miss)(s: String) = "Foo" }
class X { def m: Foo = Foo() }
class Y { def m(b: Boolean) = "Y" }
implicit def xy(x: X): Y = Y()
val x = X()
def Main = println(x.m(true))
}

package i1490j {
import scala.language.implicitConversions
class X { def e(implicit d: DummyImplicit) = "X" }
class Y { def e(y: Int) = "Y" }
implicit def xy(x: X): Y = Y()
val x = X()
def Main = println(x.e(y = 1))
}

package i1506 {
class An
class Dog extends An
class Cat extends An
class N[T](val n: String)
object N {
  given an: N[An] = new N("An")
  given dog: N[Dog] = new N("Dog")
  given cat: N[Cat] = new N("Cat")
}
def f[A, B <: A](a: A, b: B)(using x: N[A], y: N[B]): String = x.n + " " + y.n
def g[A, B <: A](a: A, b: B)(using y: N[B]): String = y.n
def h[A, B >: A](a: A, b: B)(using x: N[A], y: N[B]): String = x.n + " " + y.n
def run(): Unit = {
  println(f(new Dog, new Cat))
  println(g(new Dog, new Cat))
  println(h(new Dog, new Cat))
  println(f(new An, new Cat))
}
}

package i1510 {
import scala.compiletime.testing.*
trait P[S]; object P { inline given p[S]: P[S] = scala.compiletime.error("no") }
object Lib { inline def checks(inline code: String): Boolean = typeChecks(code) }
def run(): Unit = println(Lib.checks("val f: P[Int] ?=> Int = 1; 3"))
}

package i1516 {
class E { def at(n: Int, f: String => Int): String = "member " + f("a") }
implicit class F(e: E) { def at(n: String, f: String => Int): String = "conversion " + f(n) }

def run(): Unit = println(E().at("abc", s => s.length))
}

package i1522 {
object O:
  opaque type X = Int
  def x: X = 1
  extension (x: X) def apply(n: Int): Int = x + n
trait Conf:
  type R <: O.X
  def r: R
  def third: Int = r(3)

def run(): Unit =
  println(new Conf { type R = O.X; def r = O.x }.third)
}

package i1526 {
class S { type St; def get: St = null.asInstanceOf[St] }
type W[T] = S { type St = T }
def of[T](t: T): W[T] = new S { type St = T; override def get: T = t }
def cur(s: S)(a: s.St): s.St = a
object Test { def run(args: Array[String]): Unit = println(cur(of(1))(1.asInstanceOf)) }
}

package i1527 {
trait N[T] { def n: String }
trait Lo { given low: [T] => N[T] = new N[T] { def n = "low" } }
object N extends Lo {
  given bool: N[Boolean] = new N[Boolean] { def n = "Boolean" }
  given list: [T] => (e: N[T]) => N[List[T]] = new N[List[T]] { def n = "List " + e.n }
}
class S { type St; def get: St = null.asInstanceOf[St] }
class V[T](val v: T) extends S { type St = T; override def get: T = v }
extension (s: S) def gt: s.St = s.get
def nm[T](t: T)(using n: N[T]): String = n.n
object Test { def run(args: Array[String]): Unit = println(nm(V(List(true)).gt)) }
}

package i1528 {
class Bx[T <: Seq[Int]](val t: T) { type U = T; def u: U = t }
def bw(b: Bx[?]): b.U = b.u
object Test { def run(args: Array[String]): Unit = println(bw(Bx(List(1))).map(_ + 1)) }
}

package i1539 {
import scala.language.implicitConversions
trait TC[A] { type R; def r: R }
given i: TC[Int] with { type R = String; def r = "tcint" }
implicit def k[A](a: A)(using t: TC[A]): t.R = t.r
def Main = println(1.length)
}

package i1540 {
class A1 { def foo(i: Int) = "A1"; def me(using ops: Ops) = foo("a") }
class Ops { extension (a: A1) def foo(s: String): String = "ops" }
def Main = println(A1().me(using Ops()))
}

package i1541 {
import scala.language.implicitConversions
class Foo { def apply(s: String): String = "Foo s" }
class Bar { def apply(i: Int): String = "Bar i" }
class X { def q[T]: Foo = new Foo }
implicit def fb(f: Foo): Bar = new Bar
val x: X = new X
def Main = println(x.q(1))
}

package i1542 {
class T1[A](val name: String)
def pick[A](implicit s: T1[A] = T1[A]("default")): String = s.name
implicit def needy[A, B](using b: B): T1[A] = T1("needy")
def Main = println(pick[Int])
}

package i1542b {
class T1[A](val name: String)
object T1 { implicit def low[A]: T1[A] = T1("low") }
implicit def needy[A, B](using b: B): T1[A] = T1("needy")
def Main = println(summon[T1[Int]].name)
}

package i1543 {
import scala.language.implicitConversions
class C { def m(f: ((Int, String)) => Int): String = "member" }
class V { def m(f: (String, String) => Int): String = "conversion" }
given Conversion[C, V] = _ => V()
def run() = println(C().m((a, b) => a.length))
}

package i1552 {
import scala.language.implicitConversions
class Sh[A](val s: String)
class R(val r: String) { def foo: String = "conv " + r }
object Lib {
  given c1: Conversion[Sh[Int], R] = s => R(s.s)
  class C2 { extension [A](s: Sh[A]) def foo: String = "ext" }
  given c2: C2 = C2()
}
import Lib.{given, *}
object Test {
  def h(s: Sh[Int]): String = s.foo
  def run(args: Array[String]): Unit = println(h(Sh[Int]("a")))
}
}

package i1555 {
import scala.compiletime.*
import scala.deriving.Mirror
trait Enc[A] { def enc(a: A): String }
object Enc extends Low {
  given int: Enc[Int] = new Enc[Int] { def enc(a: Int) = a.toString }
  given list: [T] => (e: => Enc[T]) => Enc[List[T]] = new Enc[List[T]] {
    def enc(a: List[T]) = a.map(x => e.enc(x)).mkString("[", ",", "]")
  }
  inline def all[T <: Tuple]: List[Enc[Any]] = inline erasedValue[T] match {
    case _: EmptyTuple => Nil
    case _: (h *: t) => summonInline[Enc[h]].asInstanceOf[Enc[Any]] :: all[t]
  }
}
trait Low { given any: [T] => Enc[T] = new Enc[T] { def enc(a: T) = "any" } }
case class Tree(v: Int, cs: List[Tree])
object Tree {
  inline given derived: (m: Mirror.ProductOf[Tree]) => Enc[Tree] = new Enc[Tree] {
    lazy val es = Enc.all[m.MirroredElemTypes]
    def enc(a: Tree) = a.productIterator.zip(es.iterator).map((x, e) => e.enc(x)).mkString("(", ",", ")")
  }
}
inline def g[A](a: A): String = summonInline[Enc[List[A]]].enc(List(a))
def run(): Unit = println(g(Tree(1, List(Tree(2, Nil)))))
}

package i1559 {
trait M[T] { type R; def r: R }; class MC[T, X](val r: X) extends M[T] { type R = X }
object M { transparent inline given tr: [T] => M[T] = MC[T, String]("s") }
def mr[T, X](t: T)(using n: M[T] { type R = X }): X = n.r
def Main = println(mr(1).length)
}

package i1565 {
class N; given nn: N = N(); class B(val n: String) { def bar: String = n }
object Ops { extension (a: List[Int]) def bar: String = "Ops" }
object Outer { extension (a: List[Int]) def bar(using n: N): String = "Outer"; implicit def v(x: List[Int]): B = B("v"); object Inner { import Ops.*; def run: String = List(1).bar } }
def Main = println(Outer.Inner.run)
}

package i1569 {
import scala.compiletime.*

trait N[T] { def n: String }
class Q
object N { given plain: N[Int] = new N[Int] { def n = "plain" } }

inline def sg[T]: String = summonFrom { case f: (Q ?=> N[T]) => f(using Q()).n; case _ => "none" }
def Main = println(sg[Int])
}

package i1574 {
class C { def m(f: String => Int): Any = "member" }
extension (c: C) def m(f: (Int, String) => Int): Any = "extension " + f(1, "xx")
def ov(a: Int, b: String): Int = a + b.length
def ov(a: Int): Int = a
def Main() = println(C().m(ov))
}

package i1575 {
class K[A](x: A) { def m(f: A => Int): Any = f(x) }
def ov(a: Int, b: String): Int = 1
def ov(x: (Int, String)): Int = 2
def Main() = println(K((a = 1, b = "xx")).m(ov))
}

package i1576 {
import scala.language.implicitConversions
class C { def m(f: Int => Int): Any = "member" }
class V { def m(f: (Int, String) => Int): Any = "conversion " + f(1, "xx") }
given Conversion[C, V] = _ => V()
def plus(a: Int, b: String): Int = a + b.length
def Main() = println(C().m(plus _))
}

package i1581 {
class N[T](val n: String)
class Lz[T](val n: String)
class Missing[T]
trait LowL { given leaf: [T] => Lz[T] = Lz("leaf") }
object Lz extends LowL {
  given rec: [T] => (x: => Lz[List[T]], y: => Lz[Option[T]], m: Missing[T]) => Lz[List[T]] = Lz("rec")
}
trait Low { given low: [T] => (l: Lz[T]) => N[T] = N("low " + l.n) }
object N extends Low { given spec: [T] => (l: => Lz[T], m: Missing[T]) => N[T] = N("spec") }
def Main = { println(summon[N[Int]].n); println(summon[N[List[Int]]].n) }
}

package i1581b {
trait N[T] { def n: String }
def mk[T](s: String): N[T] = new N[T] { def n = s }
trait Lo { given low: [T] => N[T] = mk("low") }
object N extends Lo {
  given opt: [A] => (r: => N[A]) => N[Option[A]] = mk("opt")
  given rec: (r: => N[Option[Int]]) => N[Int] = mk("rec")
}
object Main { def bn[T](using x: => N[T]) = println(x.n); def run(args: Array[String]): Unit = bn[Int] }
}

package i1607 {
class X { type M }
class T(val n: String)
object T {
  given t(using x: X { type M = Int } = new X { type M = Int }, y: List[x.M] = Nil, z: Ordering[Int]): T =
    T("t" + y.size + z.compare(1, 2))
}
def Main = println(summon[T].n)
}

package i1615 {
class A
class U
given U()
class X { extension (using U)(a: A) def go(i: Int): String = "ext" }
object A { given x: X = X() }
object Main { def run(args: Array[String]): Unit = println(A().go(3)) }
}

package i1616 {
import scala.language.implicitConversions
class A
class U[T]
object U { given U[Int]() }
class R { def go[T](i: T): String = "conv" }
trait Lo { implicit def c(a: A): R = R() }
class X { extension [T](a: T) def go(using U[T])(i: Int): String = "ext" }
object A extends Lo { given x: X = X() }
object Main { def run(args: Array[String]): Unit = println(A().go(3)) }
}

package i1626 {
import scala.language.implicitConversions
trait N[T] { def n: String }
object N {
  given fun: N[Int => Int] = new N[Int => Int] { def n = "fun" }
  given list: [T] => (e: N[T]) => N[List[T]] = new N[List[T]] { def n = "List " + e.n }
  given int: N[Int] = new N[Int] { def n = "Int" }
}
class S { type St }
type W[T] = S { type St = T }
def of[T](t: T): W[T] = new S { type St = T }
class Co[+T]
def qc(s: S): Co[s.St] = Co()
class V(val x: String)
implicit def view[A](i: Co[A])(using n: N[A]): V = V(n.n)
def Test(): Unit = println(qc(of(List(1))).x)
}

package i1643 {
import scala.compiletime.testing.typeCheckErrors
class W { def n(i: Int): W = this; def m(w: W): W = this }
object Main { def run(x: Array[String]): Unit = {
  println(typeCheckErrors("""val w = new W; val y = w.n("s"); w.m(y)""").length)
  println(typeCheckErrors("""val w = new W; val y = w.n("s"); w.m(w.m(y))""").length)
} }
}

@main def issueexamples(): Unit =
  print("i1455: ")
  i1455.Main()
  print("i1456: ")
  i1456.Main()
  print("i1472: ")
  i1472.Main.run(Array())
  print("i1472b: ")
  i1472b.Main
  print("i1473: ")
  i1473.Main.run(Array())
  print("i1475: ")
  i1475.Main.run(Array())
  print("i1483: ")
  i1483.Main
  print("i1487: ")
  i1487.m()
  print("i1490a: ")
  i1490a.Main
  print("i1490b: ")
  i1490b.Main
  print("i1490c: ")
  i1490c.Main
  print("i1490d: ")
  i1490d.Main
  print("i1490e: ")
  i1490e.Main
  print("i1490f: ")
  i1490f.Main
  print("i1490g: ")
  i1490g.Main
  print("i1490h: ")
  i1490h.Main
  print("i1490i: ")
  i1490i.Main
  print("i1490j: ")
  i1490j.Main
  print("i1506: ")
  i1506.run()
  print("i1510: ")
  i1510.run()
  print("i1516: ")
  i1516.run()
  print("i1522: ")
  i1522.run()
  print("i1526: ")
  i1526.Test.run(Array())
  print("i1527: ")
  i1527.Test.run(Array())
  print("i1528: ")
  i1528.Test.run(Array())
  print("i1539: ")
  i1539.Main
  print("i1540: ")
  i1540.Main
  print("i1541: ")
  i1541.Main
  print("i1542: ")
  i1542.Main
  print("i1542b: ")
  i1542b.Main
  print("i1543: ")
  i1543.run()
  print("i1552: ")
  i1552.Test.run(Array())
  print("i1555: ")
  i1555.run()
  print("i1559: ")
  i1559.Main
  print("i1565: ")
  i1565.Main
  print("i1569: ")
  i1569.Main
  print("i1574: ")
  i1574.Main()
  print("i1575: ")
  i1575.Main()
  print("i1576: ")
  i1576.Main()
  print("i1581: ")
  i1581.Main
  print("i1581b: ")
  i1581b.Main.run(Array())
  print("i1607: ")
  i1607.Main
  print("i1615: ")
  i1615.Main.run(Array())
  print("i1616: ")
  i1616.Main.run(Array())
  print("i1626: ")
  i1626.Test()
  print("i1643: ")
  i1643.Main.run(Array())
