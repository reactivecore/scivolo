import scala.compiletime.*
import scala.deriving.Mirror
import scala.language.implicitConversions

// Extension methods in scope that fail, and the conversions and givens searched beside them.

object AmbiguousUsing {
  class D(val n: String)
  given dd: D = D("dd")
  class N[T](val n: String)
  object N { given nInt: N[Int] = N("nInt"); given nString: N[String] = N("nString") }
  class M(val n: String) { def run(using d: D)(f: Int => Int): String = n + ".run" }
  class A1
  implicit def c0(x: A1): M = M("c0")
  extension (x: A1) def run[B](using n: N[B])(f: Int => B): String = "ext"
  object Inner { def run: String = A1().run((x: Int) => x) }
}

object MissingUsing {
  trait N[T] { def n: String }
  def mk[T](s: String): N[T] = new N[T] { def n = s }
  object N { given nInt: N[Int] = mk("nInt"); given nList: [A] => (e: N[A]) => N[List[A]] = mk("nList") }
  class B1(val n: String) { def bar = n + ".bar" }
  extension [T](a: T)(using n: N[T]) def bar: String = "ext(" + n.n + ")"
  object Inner { implicit def v(x: List[Int]): B1 = B1("v"); def run: String = Nil.bar + " " + List(1).bar }
}

object AmbiguousName {
  class N; given nn: N = N(); class B(val n: String) { def bar: String = n }
  object Ops { extension (a: List[Int]) def bar: String = "Ops" }
  extension (a: List[Int]) def bar(using n: N): String = "outer"
  implicit def v(x: List[Int]): B = B("v")
  object Inner { import Ops.*; def run: String = List(1).bar }
}

object UsingBeforeReceiver {
  class U(val n: String); object U { given U("u") }
  class A[T](val t: T)
  object A { given x: X = X() }
  class X { extension [T](using u: U)(a: A[T]) def go(i: Int)(using d: DummyImplicit): String = u.n + i + a.t }
  class P
  class R { def go(i: Int): String = "conversion" }
  trait Lo { implicit def c(p: P): R = R() }
  object P extends Lo { given y: Y = Y() }
  class Y {
    extension (using DummyImplicit)(p: P) def go(i: Int): String = "ext " + i
    extension (b: String) def go(s: String): String = s
  }
  def run() = { println(A(1).go(3)); println(A("s").go(4)); println(P().go(5)) }
}

object DependentResult {
  trait TC[A] { type R; def r: R }
  given i: TC[Int] with { type R = String; def r = "tcint" }
  implicit def k[A](a: A)(using t: TC[A]): t.R = t.r
  def run() = println(1.length)
}

object HigherKindedUsing {
  class N[A](n: String) { override def toString = n }
  class Mo[F[_]](n: String) { override def toString = n }
  class St[A](val a: A) { def around(s: Boolean): String = "own" }
  class Ops[F[_], A](val fa: F[A]) { def around(using M: Mo[F])(a: A): String = s"$M" }
  implicit def toOps[F[_], A](fa: F[A]): Ops[F, A] = new Ops(fa)
  given mSt: Mo[St]("mSt")
  given nInt: N[Int]("nInt")
  def run() = { val st: St[Int] = St(1); println(st.around(1)) }
}

object NeedyCandidate {
  class T1[A](val name: String)
  class T2[A](val name: String)
  object T2 { implicit def low[A]: T2[A] = T2("low") }
  def pick[A](implicit s: T1[A] = T1[A]("default")): String = s.name
  implicit def needy1[A, B](using b: B): T1[A] = T1("needy")
  implicit def needy2[A, B](using b: B): T2[A] = T2("needy")
  def run() = { println(pick[Int]); println(summon[T2[Int]].name) }
}

object GivenExtension {
  class Sh[A](val s: String)
  class R(val r: String) { def foo: String = "conversion " + r }
  object Lib {
    given c1: Conversion[Sh[Int], R] = s => R(s.s)
    class C2 { extension [A](s: Sh[A]) def foo: String = "ext" }
    given c2: C2 = C2()
  }
  import Lib.{given, *}
  def run() = println(Sh[Int]("a").foo)
}

object InlineDerived {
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
  def run() = println(g(Tree(1, List(Tree(2, Nil)))))
}

object TransparentGiven {
  trait M[T] { type R; def r: R }
  class MC[T, X](val r: X) extends M[T] { type R = X }
  object M { transparent inline given tr: [T] => M[T] = MC[T, String]("s") }
  def mr[T, X](t: T)(using n: M[T] { type R = X }): X = n.r
  def run() = println(mr(1).length)
}

object ByNameCandidates {
  class N[T](val n: String)
  class Lz[T](val n: String)
  class Missing[T]
  trait LowL { given leaf: [T] => Lz[T] = Lz("leaf") }
  object Lz extends LowL {
    given rec: [T] => (x: => Lz[List[T]], y: => Lz[Option[T]], m: Missing[T]) => Lz[List[T]] = Lz("rec")
  }
  trait Low { given low: [T] => (l: Lz[T]) => N[T] = N("low " + l.n) }
  object N extends Low { given spec: [T] => (l: => Lz[T], m: Missing[T]) => N[T] = N("spec") }
  def run() = { println(summon[N[Int]].n); println(summon[N[List[Int]]].n) }
}

@main def Test = {
  println(AmbiguousUsing.Inner.run)
  println(MissingUsing.Inner.run)
  println(AmbiguousName.Inner.run)
  UsingBeforeReceiver.run()
  DependentResult.run()
  HigherKindedUsing.run()
  NeedyCandidate.run()
  GivenExtension.run()
  InlineDerived.run()
  TransparentGiven.run()
  ByNameCandidates.run()
}
