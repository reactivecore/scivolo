/** Calls of members with `using` clauses on qualifiers converted by an implicit conversion, which are
  * not converted once more when the clause comes before the arguments.
  */
import scala.compiletime.testing.{typeCheckErrors, typeChecks}
import scala.language.implicitConversions

trait Monad[F[_]] { def n: String }
class St[A](val a: A) { def around(s: Boolean): String = "own" }
given Monad[St] { def n = "St" }
class Sh[A](val s: String)
given Sh[Int]("Int")
given Sh[String]("String")

class Ops[F[_], A](val fa: F[A]) {
  def before(using M: Monad[F])(p: A => Int): String = "before " + M.n + p(1.asInstanceOf[A])
  def around(using M: Monad[F])(a: A): String = "around " + M.n
  def after(p: A => Int)(using M: Monad[F]): String = "after " + M.n + p(1.asInstanceOf[A])
  def between(p: A => Int)(using M: Monad[F])(q: A => Int): String = "between " + M.n + p(1.asInstanceOf[A]) + q(2.asInstanceOf[A])
  def bound[B: Sh](p: A => B): String = "bound " + summon[Sh[B]].s + p(1.asInstanceOf[A])
  def old[B](p: A => B)(implicit s: Sh[B]): String = "old " + s.s + p(1.asInstanceOf[A])
  def curried(using M: Monad[F])(p: A => A => Int): String = "curried " + M.n + p(1.asInstanceOf[A])(2.asInstanceOf[A])
  def named(using M: Monad[F])(p: A => Int, i: Int = 7): String = "named " + M.n + p(1.asInstanceOf[A]) + i
  def two(using M: Monad[F])(using s: Sh[A])(p: (A, A) => Int): String = "two " + M.n + s.s + p(1.asInstanceOf[A], 2.asInstanceOf[A])
  def plain(using M: Monad[F])(s: String): String = "plain " + s
  infix def in(using M: Monad[F])(p: A => Int): String = "in " + p(1.asInstanceOf[A])
  def tupled(using M: Monad[F])(p: ((A, A)) => Int): String = "tupled " + p((1.asInstanceOf[A], 2.asInstanceOf[A]))
  def over(using M: Monad[F])(p: A => Int): String = "over function " + p(1.asInstanceOf[A])
  def over(using M: Monad[F])(s: String): String = "over " + s
  def poly[B](using M: Monad[F])(p: A => B): String = "poly " + p(1.asInstanceOf[A])
  def chained(using M: Monad[F])(p: A => Int): F[A] = fa
  def cases(using M: Monad[F])(p: A => Int): String = "cases " + p(1.asInstanceOf[A])
}
implicit def toOps[F[_], A](fa: F[A]): Ops[F, A] = new Ops(fa)

class Direct {
  def lambda(using s: Sh[Int])(p: Int => Int) = "Direct " + s.s
  def text(using s: Sh[Int])(i: Int) = "Direct " + s.s
}
class Other {
  def lambda(p: (Int, Int) => Int) = "Other"
  def text(s: String) = "Other"
}
implicit def other(d: Direct): Other = Other()

class Show[F[_]](n: String) { override def toString = n }
object Show {
  given any: [F[_]] => Show[F] = Show("any")
  given st: Show[St] = Show("st")
  given box: Show[Boxes.Box] = Show("box")
}
class Shown[F[_], A](val fa: F[A]) {
  def before(using M: Show[F])(p: A => Int): String = M.toString
  def plain(using M: Show[F])(s: String): String = M.toString
  def after(p: A => Int)(using M: Show[F]): String = M.toString
  def over(using M: Show[F])(p: A => Int): String = M.toString
  def over(using M: Show[F])(s: String): String = M.toString
}
object Shown {
  implicit def toShown[F[_], A](fa: F[A]): Shown[F, A] = new Shown(fa)
}

object Second {
  class A1 {
    def after(i: Int)(using s: Sh[Int]) = "A1 " + s.s
    def lambda(p: Int => Int)(using s: Sh[Int]) = "A1 " + s.s
    def before(using s: Sh[Int])(i: Int) = "A1 " + s.s
    def beforeLambda(using s: Sh[Int])(p: Int => Int) = "A1 " + s.s
    def over(using s: Sh[Int])(i: Int) = "A1 Int"
    def over(using s: Sh[Int])(i: Boolean) = "A1 Boolean"
    def overLambda(using s: Sh[Int])(p: Int => Int) = "A1 Int"
    def overLambda(using s: Sh[Int])(p: (Int, Int, Int) => Int) = "A1 Int3"
    def bound[T: Sh](t: List[T]) = "A1 " + summon[Sh[T]].s
    def missing(i: Int)(using s: Sh[Double]) = "A1"
    def apply(using s: Sh[Int])(i: Int) = "A1.apply"
    def named(using s: Sh[Int])(x: Int) = "A1.named"
  }
  class B1 {
    def after(s: String) = "B1"
    def lambda(p: (Int, Int) => Int) = "B1 " + p(1, 2)
    def before(s: String) = "B1"
    def beforeLambda(p: (Int, Int) => Int) = "B1"
    def over(s: String) = "B1"
    def overLambda(p: (Int, Int) => Int) = "B1 " + p(1, 2)
    def bound(s: String) = "B1"
    def missing(i: Int) = "B1"
    def apply(s: String) = "B1.apply"
    def named(y: Int) = "B1.named"
  }
  implicit def one(x: Symbol): A1 = A1()
  implicit def two(x: A1): B1 = B1()
  val s = Symbol("s")
  val a = A1()
}

inline def first(inline code: String): String =
  typeCheckErrors(code).headOption.fold("no error")(_.message.linesIterator.next())

@main def convertedusings(): Unit = {
  val st = St(1)
  println(st.before(_ + 1))
  println(st.before(x => x + 1))
  println(st.before { x => x + 1 })
  println(st.before((x: Int) => x + 1))
  println(st.after(_ + 1))
  println(st.between(_ + 1)(_ + 2))
  println(st.bound(_ + 1))
  println(st.bound(x => "s" + x))
  println(st.old(_ + 1))
  println(st.curried(x => y => x + y))
  println(st.named(p = _ + 1))
  println(st.named(i = 3, p = _ + 1))
  println(st.two(_ + _))
  println(st.two((x, y) => x * y))
  println(st.plain("a"))
  println(st in (_ + 1))
  println(st in { x => x })
  println(st.tupled((x, y) => x + y))
  println(st.over(_ + 1) + st.over("b"))
  println(st.poly(_ + 1) + st.poly[Int](_ + 1))
  println(st.cases { case 1 => 5; case _ => 6 })
  println(st.chained(_ + 1).a)
  println(st.chained(_ + 1).chained { x => x }.plain("a"))
  println(st.before(using summon[Monad[St]])(_ + 1))
  println(toOps(st).before(_ + 1))

  import Second.*
  println(s.after(1) + s.after("a"))
  println(s.lambda(x => x) + s.lambda((x, y) => x + y))
  println(s.before(1) + s.beforeLambda(_ + 1))
  println(s.over(1) + s.over(true) + s.over("a") + a.over("a"))
  println(s.overLambda(_ + 1) + s.overLambda((x, y, z) => x) + s.overLambda((x, y) => x) + a.overLambda((x, y) => y))
  println(s.bound(List(1)) + s.bound("a"))
  println(Direct().lambda(_ + 1) + Direct().text(1))
  println(typeChecks("""Direct().lambda((x, y) => x)"""))
  println(first("""Direct().text("a")"""))
  println(first("""Second.s.before("a")"""))
  println(first("""Second.a.before("a")"""))
  println(typeChecks("""Second.s.beforeLambda((x, y) => x)"""))
  println(typeChecks("""Second.a.beforeLambda((x, y) => x)"""))
  println(first("""Second.s.missing(1)""").take(25))
  println(first("""Second.a.missing(1)""").take(25))
  println(typeChecks("""Second.s.named(y = 1)"""))
  println(typeChecks("""Second.a.named(y = 1)"""))
  println(first("""Second.a("a")"""))
  println(first("""Second.s.after(true)"""))
  println(first("""Second.s.after(1.5)"""))
  println(first("""Second.s.bound(1)"""))
  println(first("""St(1).plain(1)"""))
  val stable = St(1)
  println(stable.around(1))
  println(first("""St[Int](1).around("a")"""))
  println(typeChecks("""St(1).before((x, y) => x)"""))
  println(first("""St("a").before(x => x)"""))
  givens()
}

def givens(): Unit = {
  import Shown.toShown
  val shown = toShown(St(1))
  println(shown.before(_ + 1) + shown.plain("a") + shown.after(_ + 1) + shown.over(_ + 1) + shown.over("a"))
  println(Boxes.shown)
}

object Boxes {
  class Box[A](val a: A)
  import Shown.toShown
  def shown = Box(1).before(_ + 1) + Box(1).plain("a") + Box(1).after(_ + 1) + Box(1).over(_ + 1) + Box(1).over("a")
}
