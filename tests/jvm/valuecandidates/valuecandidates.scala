import scala.compiletime.testing.typeChecks
import scala.language.implicitConversions

/** Candidates of the implicit search typed as other expressions: which given a goal finds. */
trait N[-T] { def n: String }
def mk[T](s: String): N[T] = new N[T] { def n = s }
class P; class Q extends P
class In[T]; class Co[+T]

object Constructors {
  object A {
    given g0: [F[_]] => N[F[Q]] = mk("g0")
    given g1: N[In[P]] = mk("g1")
    implicit def g2[A]: N[In[A]] = mk("g2")
    given x: [A <: AnyVal] => N[A] = mk("x")
    def run: String = implicitly[N[In[In[Int]]]].n
  }
  object B {
    trait M[-T] { def n: String }
    def mm[T](s: String): M[T] = new M[T] { def n = s }
    trait Lo { given g0: M[List[P]] = mm("g0"); given g4: M[Q] = mm("g4") }
    object M extends Lo { given g2: [A] => M[A] = mm("g2"); given g3: [A <: P] => M[List[A]] = mm("g3") }
    given x: [F[_]] => M[F[Int]] = mm("x")
    def run: String = summon[M[List[P]]].n
  }
  object C {
    trait M[-T] { def n: String }
    def mm[T](s: String): M[T] = new M[T] { def n = s }
    trait Lo { given g2: [A] => M[List[A]] = mm("g2") }
    object M extends Lo { implicit def g0[F[_]]: M[F[Int]] = mm("g0"); given g1: [A] => M[List[A]] = mm("g1") }
    def id[T](x: T)(using m: M[T]): String = m.n
    object Inner { given g3: M[List[P]] = mm("g3"); def run: String = id(List(1, "a")) }
  }
  object D {
    trait M[-T] { def n: String }
    def mm[T](s: String): M[T] = new M[T] { def n = s }
    object M { given g1: M[Co[P]] = mm("g1"); given g3: [F[_]] => M[F[Q]] = mm("g3") }
    def run: String = implicitly[M[Co[P]]].n
  }
}

object Checks {
  class X; class Y
  implicit def xy(x: X): Y = Y()
  trait M[T] { def n: String }
  transparent inline given a: M[Int] = new M[Int] { def n = "a " + typeChecks("val y: Y = X()") }
  def run: String = summon[M[Int]].n
}

/** Givens whose declared type does not fit, though their expansion or adapted value would. */
object Declared {
  trait M[-T] { def n: String }
  def mm[T](s: String): M[T] = new M[T] { def n = s }
  object Module
  def f[T](t: T)(using m: M[T]): String = m.n

  object Expanded {
    object Other { given low: [T] => M[T] = mm("low ") }
    import Other.low
    object Inner {
      transparent inline given int: M[Int] = mm("int ")
      def run: String = f(Module) + f("a") + f(1) + f(None) + f(Nil)
    }
  }
  object Alone {
    transparent inline given int: M[Int] = mm("int")
    def run: String = "module " + typeChecks("f(Module)")
  }
  class Discarded[T](a: T) {
    given g: T = a
    def unit(using x: Unit): String = "unit"
    def run: String = "unit " + typeChecks("unit")
  }
}

/** Goals that are the singleton type of a candidate, or of its class. */
object Singletons {
  class K(val n: String) { given in: String = n }
  trait M[T] { def n: String }
  transparent inline def same(using x: K): x.type = x
  def needs[T <: K & Singleton](using x: T): String = x.n
  def two(a: K, b: K): String = {
    given a.type = a
    given b.type = b
    needs[a.type] + needs[b.type]
  }
  def param(using a: K): String = needs[a.type]
  def inlined(using K): String = needs[same.type]
  def lambda: K ?=> String = needs[same.type]
  object Path { val k: K = K("path "); given g: K = K("member "); given al: k.type = k }
  def member: String = { import Path.g; needs[Path.g.type] }
  def alias: String = { import Path.al; needs[Path.k.type] + needs[Path.al.type] }
  def selected: String = { val k = K("selected "); import k.in; summon[k.in.type] }
  def local: String = { implicit val v: K = K("val "); val w: v.type = v; needs[v.type] + needs[w.type] }
  def function: String = {
    given f: (Int => String) = i => s"f$i "
    val x: f.type = summon[f.type]
    x(1)
  }
  def open: String = { given c: K = K("open "); def f[T <: K & Singleton](t: T)(using x: T): String = x.n; f(c) }
  def bounded: String = {
    given c: K = K("bounded ")
    def f[T <: Singleton](t: T)(using x: M[T]): String = x.n
    given m: M[c.type] { def n = "of " + c.n }
    f(c)
  }
  def other: String = { given c: K = K("c"); val d = K("d"); "other " + typeChecks("needs[d.type]") }
  given obj: M[Int] { def n = "object "; def own = "own " }
  given cls: [T] => M[List[T]] { def n = "class "; def own = "own class " }
  def owned: String = summon[obj.type].own + summon[cls[Int]].own
  def run: String = param(using K("param ")) + inlined(using K("inlined ")) + lambda(using K("lambda ")) +
    two(K("a "), K("b ")) + member + alias + selected + local + function + open + bounded + other
}

/** Goals that are context function types. */
object Functions {
  trait M[-T] { def n: String }
  def mm[T](s: String): M[T] = new M[T] { def n = s }
  class R; class U[T]
  given U[Int] = U()
  given [T] => U[List[T]] = U()
  object M { given g0: [F[_]] => M[F[Int]] = mm("g0 ") }
  def fc[T](using m: U[Int] ?=> M[T]): String = m.n
  object Low {
    given low: M[Any] = mm("low ")
    object Inner { import M.g0; def run: String = fc[R] + fc[List[Int]] }
  }
  object Bounded {
    trait B[-T]
    given b: [A <: P] => B[A] = new B[A] {}
    def fb[T](using x: U[T] ?=> B[T]): String = "b"
    def run: String = "bounded " + typeChecks("fb[R]")
  }
}

/** A type constructor variable with a lower bound, looked for beside a conversion that does not fit. */
object Constructor {
  class M[F[_]](val n: String)
  class S[A]
  class Sub extends S[Int]
  object M { given ms: M[S] = M("ms") }
  class Ops[F[_], A](fa: F[A]) { def show(s: String): String = s }
  implicit def ops[A](fa: S[A]): Ops[S, A] = Ops(fa)
  extension [F[_], A](fa: F[A]) def show(using m: M[F])(a: A): String = m.n
  def run: String = Sub().show(1)
}

@main def valuecandidates(): Unit = {
  println("1 " + Constructors.A.run)
  println("2 " + Constructors.B.run)
  println("3 " + Constructors.C.Inner.run)
  println("4 " + Constructors.D.run)
  println("5 " + Checks.run)
  println("6 " + Declared.Expanded.Inner.run)
  println("7 " + Declared.Alone.run)
  println("8 " + Declared.Discarded(1).run)
  println("9 " + Functions.Low.Inner.run)
  println("10 " + Functions.Bounded.run)
  println("11 " + Constructor.run)
  println("12 " + Singletons.run)
  println("13 " + Singletons.owned)
}
