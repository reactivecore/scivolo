import scala.compiletime.testing.typeChecks
import scala.language.implicitConversions

/** Conversions whose result fits the type searched only once adapted, and values converted only with
  * the wildcards of their type captured.
  */
class M(val n: String) {
  def foo: String = n + ".foo"
  def bar(s: String): String = n + ".bar"
  def apply(s: String): String = n + ".apply"
}
object M { implicit def any[A](a: A): M = M("companion") }

class Inv[T](val v: T) { def bar(i: Int): String = "Inv.bar" }
class P
class Q extends P
class R
class S
object S { given S = S() }
class Missing

def m(x: M): String = x.n
def sub[T <: M](x: T): String = x.n
def inv[T](x: Inv[T]): String = "inv " + x.v
def overloaded[T](x: Inv[T]): String = "overloaded"
def overloaded(x: Int): String = "int"

object ContextResult {
  implicit def x(a: Int): DummyImplicit ?=> M = M("context")
  val all = List(m(1), 1.foo, 1.bar("a"), 1("a"), sub(1), List[M](1).head.n, { val f: DummyImplicit ?=> M = 1; f.n })
}
object WidenedContextResult { implicit def x(a: Long): DummyImplicit ?=> M = M("context"); val s = m(1) }
object NestedContextResult { implicit def x(a: Int)(using S): DummyImplicit ?=> S ?=> M = M("context"); val s = m(1) }
object MissingContext { implicit def x(a: Int): Missing ?=> M = M("context"); val s = m(1) }
object GenericContextResult {
  implicit def x[A](a: A): S ?=> List[A] = List(a)
  def ints(l: List[Int]): String = l.toString
  def list[B](l: List[B]): String = l.toString
  val s = ints(1) + list(2)
}
object FunctionInContext { implicit def x(a: Int): S ?=> (Int => M) = i => M(s"$a$i"); val s = { val f: Int => M = 1; f(2).n } }

object Captured {
  given x: [T] => Conversion[Inv[T], M] = _ => M("given")
  def d: Inv[?] = Inv(1)
  val stable: Inv[?] = Inv(1)
  def h(x: M): String = x.n
  def h(x: Int): String = "int"
  val all = List(m(d), m(stable), d.foo, stable.bar("a"), h(d), List[M](d, d).map(_.n).mkString("+"))
}
object CapturedWithin { given x: [T <: P] => Conversion[Inv[T], M] = _ => M("given"); def d: Inv[? <: Q] = Inv(Q()); val s = m(d) }
object CapturedOutside { given x: [T <: P] => Conversion[Inv[T], M] = _ => M("given"); def d: Inv[?] = Inv(Q()); val s = m(d) }
object CapturedUsing { given x: [T] => (s: S) => Conversion[Inv[T], M] = _ => M("given"); def d: Inv[?] = Inv(1); val s = m(d) }
object CapturedByName { implicit def x[T](a: => Inv[T]): M = M("by name"); def d: Inv[?] = Inv(1); val s = m(d) }

object WildcardResult {
  implicit def c(r: R): Inv[?] = Inv(1)
  extension [T](x: Inv[T]) def ext: String = "ext " + x.v
  val all = List(inv(R()), overloaded(R()), R().ext)
}
object BoundedWildcardResult {
  implicit def c(r: R): Inv[? <: P] = Inv(Q())
  def bounded[T <: P](x: Inv[T]): String = "bounded"
  val s = bounded(R())
}

/** Code an inline conversion checks may be converted itself. */
object InlineConversions {
  class X; class Y
  implicit def xy(x: X): Y = Y()
  object Plain { implicit inline def c(a: Int): M = M("inline " + typeChecks("val y: Y = X()")); val s = m(1) + 1.n }
  object Using {
    implicit inline def c(a: Int)(using DummyImplicit): M = M("using " + typeChecks("val y: Y = X()"))
    val s = m(1) + 1.n
  }
}

/** The expansion of a transparent inline conversion converts nothing, and says so to its `typeChecks`;
  * an inline call left in it does.
  */
object TransparentConversions {
  class X; class Y
  implicit def xy(x: X): Y = Y()
  inline def late: Boolean = typeChecks("val y: Y = X()")
  implicit transparent inline def c(a: Int): M =
    M("transparent " + typeChecks("val y: Y = X()") + typeChecks("val y: Y = 1") + late)
  val s = m(1) + 1.n
}

/** Code checked in an inline conversion, by a value and by a selection that need a conversion: only an
  * expansion after the search has them.
  */
object CheckedInConversions {
  class X; class Y { def y = 1 }
  implicit def xy(x: X): Y = Y()
  object Transparent {
    implicit transparent inline def c(a: Int): M = M("" + typeChecks("val y: Y = X()") + typeChecks("X().y"))
    val s = m(1)
  }
  object Plain {
    implicit inline def c(a: Int): M = M("" + typeChecks("val y: Y = X()") + typeChecks("X().y"))
    val s = m(1)
  }
}

/** The goal constrains the type arguments of a conversion also below its context function. */
class Box[A](val a: A)
object GoalBelowContext {
  implicit def box[A](a: A): S ?=> Box[A] = Box(a)
  val long: Box[Long] = 1
  val any: Box[Any] = "any"
  val s = s"${long.a} ${any.a}"
}

/** A value whose `apply` does not take the argument, converted to a context function. */
object AppliedContextResult {
  class F { def apply(s: String): String = "F" }
  class G { def apply(i: Int): String = "G" }
  implicit def fg(f: F): S ?=> G = G()
  val f = F()
  val s = f(1) + f.apply(2) + f("a")
}

@main def adaptedviews(): Unit = {
  println(ContextResult.all)
  println(List(WidenedContextResult.s, NestedContextResult.s, MissingContext.s))
  println(List(GenericContextResult.s, FunctionInContext.s))
  println(Captured.all)
  println(List(CapturedWithin.s, CapturedOutside.s, CapturedUsing.s, CapturedByName.s))
  println(WildcardResult.all)
  println(BoundedWildcardResult.s)
  println(InlineConversions.Plain.s + InlineConversions.Using.s)
  println(TransparentConversions.s)
  println(List(CheckedInConversions.Transparent.s, CheckedInConversions.Plain.s))
  println(List(GoalBelowContext.s, AppliedContextResult.s))
}
