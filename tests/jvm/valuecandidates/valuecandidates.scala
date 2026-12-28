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

@main def valuecandidates(): Unit = {
  println("1 " + Constructors.A.run)
  println("2 " + Constructors.B.run)
  println("3 " + Constructors.C.Inner.run)
  println("4 " + Constructors.D.run)
  println("5 " + Checks.run)
}
