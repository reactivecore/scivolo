import scala.compiletime.*
import scala.compiletime.testing.typeChecks
import scala.language.implicitConversions
import scala.util.NotGiven

object BoundedAbove {
  trait N[-T] { def n: String }
  def mk[T](s: String): N[T] = new N[T] { def n = s }
  class P; class Q extends P
  trait Lo { given g0: N[List[P]] = mk("g0"); given g4: N[Q] = mk("g4") }
  object N extends Lo { given g2: [A] => N[A] = mk("g2"); given g3: [A <: P] => N[List[A]] = mk("g3") }
  object Outer { given x: [F[_]] => N[F[Int]] = mk("x"); def run: String = summon[N[List[P]]].n }
}

object TransparentGiven {
  trait N[-T] { def n: String }
  def mk[T](s: String): N[T] = new N[T] { def n = s }
  trait Lo { given lo: [T] => N[T] = mk("lo") }
  object N extends Lo { transparent inline given g: [A <: AnyVal] => N[A] = mk("g") }
  def f[T](t: T)(using x: N[T]): String = x.n
  def run: String = f("a") + f(1) + f(true) + f(List(1))
}

object NestedSearches {
  class Named[A](val name: String)
  object Named { implicit def c1[B](implicit b: NotGiven[B]): Named[Int] = Named("c1") }

  class X[A]
  class T1[A](val name: String)
  object T1 { implicit def low[A](x: X[A]): T1[A] = T1("low") }
  object Defaulted {
    implicit def c0[A](x: X[A])(using b: A = null): T1[A] = T1("c0")
    def run: String = { val x: T1[Int] = X[Int](); x.name }
  }

  class T2[A](val name: String)
  trait Lo { implicit def low[A]: T2[A] = T2("low") }
  object T2 extends Lo { implicit def c0[A, B](implicit b: => B): T2[A] = T2("c0") }

  def run: String = summon[Named[Int]].name + " " + Defaulted.run + " " + summon[T2[Int]].name
}

object ByNameNotGiven {
  class Any1[A](val name: String)
  object Any1 { implicit def c[B](implicit b: => NotGiven[B]): Any1[Int] = Any1("c") }
  class Some1[A](val name: String)
  object Some1 { given c: [B] => (b: => NotGiven[Option[B]]) => Some1[Int] = Some1("c") }
  def run: String = s"${typeChecks("summon[Any1[Int]]")} ${summon[Some1[Int]].name}"
}

object InlineConversion {
  class V(val s: String)
  object V {
    inline given c: [T] => Conversion[T, V] = summonFrom {
      case o: Ordering[T] => (t: T) => new V("ord" + t)
      case _ => error("no conv")
    }
  }
  inline def checks(inline c: String): Boolean = typeChecks(c)
  def run: String = { val v: V = 1; s"${v.s} ${checks("val v: V = 1; v")}" }
}

object Healed {
  trait T[A] { def n: String }
  def mk[A](s: String): T[A] = new T[A] { def n = s }
  trait Lo { given x: T[Int] = mk("x"); given y: T[Int] = mk("y") }
  object T extends Lo { given z: (d: DummyImplicit) => T[Int] = mk("z") }
  def run: String = summon[T[Int]].n
}

object candidaterank {
  def main(args: Array[String]): Unit = {
    println(BoundedAbove.Outer.run)
    println(TransparentGiven.run)
    println(NestedSearches.run)
    println(ByNameNotGiven.run)
    println(InlineConversion.run)
    println(Healed.run)
  }
}
