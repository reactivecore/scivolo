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

@main def shadowedconversions(): Unit =
  println(List(K.single, K.list))
  List(Methods.In.all, Results.In.all, Bounds.In.all, Values.In.all, Members.In.all, Imports.In.all, Extensions.In.all)
    .foreach(println)
