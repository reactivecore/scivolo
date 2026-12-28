/** Conversions of an outer scope or an import that an inner one of the same name does not hide. */
import scala.language.implicitConversions

class V(val s: String)
implicit def cv[A](a: A): V = V("outer")
object K:
  implicit def cv[F[_], A](a: F[A]): V = V("inner")
  val single = (1: V).s
  val list = (List(1): V).s

class M(val n: String)
object M { implicit def any[A](a: A): M = M("companion") }
class N(val n: String)

def m(x: M) = x.n
def n(x: N) = x.n

object Methods:
  implicit def x(i: Int): M = M("outer")
  object In:
    implicit def x(s: String): M = M("inner")
    val all = List(m(1), m("a"), m(true))

object Results:
  implicit def x(i: Int): M = M("outer")
  object In:
    implicit def x(i: Int): N = N("inner")
    val all = List(m(1), n(1))

object Bounds:
  implicit def x[A](a: A): M = M("outer")
  object In:
    implicit def x[A <: AnyVal](a: A): M = M("inner")
    val all = List(m(1), m("a"))

object Values:
  given x: Conversion[Int, M] = _ => M("outer")
  object In:
    given x: Conversion[String, M] = _ => M("inner")
    val all = List(m(1), m("a"), m(true))

class A1 { def foo = "A1.foo" }
class B1 { def foo = "B1.foo"; def bar = "B1.bar" }
object Members:
  implicit def x[A](a: A): B1 = B1()
  object In:
    implicit def x(i: Int): A1 = A1()
    val all = List(1.foo, "a".foo, 1.bar)

object First { implicit def x(i: Int): M = M("first") }
object Second { implicit def x(s: String): M = M("second") }
object Imports:
  import First.*
  object In:
    import Second.*
    val all = List(m(1), m("a"))

class IntOps { extension (i: Int) def shown = "int" }
class TextOps { extension (s: String) def shown = "text" }
object Extensions:
  given ops: IntOps = IntOps()
  object In:
    given ops: TextOps = TextOps()
    val all = List(1.shown, "a".shown)

trait H { type T; def t: T }

/** An inner conversion that does not convert the value hides the outer one where its type alone leaves that open. */
object Hiding:
  implicit def x[A](a: A): M = M("outer")
  object ByValue:
    given x: [A <: AnyVal] => Conversion[A, M] = _ => M("inner")
    val all = List(m(1), m("a"))
  object AfterUsing:
    implicit def x[A <: AnyVal](using DummyImplicit)(a: A): M = M("inner")
    val all = List(m(1), m("a"))
  object BySingleton:
    implicit def x[A <: Singleton & Int](a: A): M = M("inner")
    val all = List(m(1), m("a"))
  object ByResult:
    implicit def x(h: H): h.T = h.t
    val all = List(m(new H { type T = M; def t = M("inner") }), m(new H { type T = Int; def t = 1 }))

object NotHiding:
  implicit def x(s: String): M = M("outer")
  implicit def y(i: Int): B1 = B1()
  object In:
    implicit def x(s: "a" | "b"): M = M("inner")
    class Private { private def foo = "Private.foo"; def shown = foo }
    implicit def y(i: Int): Private = Private()
    val all = List(m("a"), 1.foo)

object Widened { implicit def long2bigInt(i: Int): BigInt = BigInt(-i) }
object Library:
  import Widened.*
  object In { import BigInt.long2bigInt; val one: BigInt = 1 }

object Opaques:
  implicit class OfInt(i: Int) { def shown = "int" }
  object Ids:
    opaque type Id = Int
    object Id { implicit class OfId(i: Id) { def shown = "id" } }
    val own: Id = 1
    val byPath: Ids.Id = 2
    val all = List(own.shown, byPath.shown)

@main def shadowedconversions(): Unit =
  println(List(K.single, K.list))
  List(Methods.In.all, Results.In.all, Bounds.In.all, Values.In.all, Members.In.all, Imports.In.all, Extensions.In.all)
    .foreach(println)
  List(Hiding.ByValue.all, Hiding.AfterUsing.all, Hiding.BySingleton.all, Hiding.ByResult.all).foreach(println)
  println(List(NotHiding.In.all, Library.In.one, Opaques.Ids.all))
