import scala.compiletime.testing.typeChecks
import scala.language.implicitConversions

/** The code of `typeChecks` in a non-transparent inline method is typed in the inlining phase, where a
 *  context function is neither applied nor made and no `apply` of a companion is inserted (#1610).
 */
class M(val n: String) { def foo(s: String) = n + ".foo" }
class X
object Outer {
  implicit transparent inline def c1(x: Any): DummyImplicit ?=> M = M("c1" + typeChecks("val y: Int = Y()"))
  object Inner {
    implicit inline def c0(x: Int): M = M("c0" + typeChecks("val y: M = X()"))
    def run: String = 1.foo("a")
    def direct: Boolean = typeChecks("val y: M = X()")
  }
}
object Plain {
  implicit def c1(x: Any): M = M("c1")
  inline def check: Boolean = typeChecks("val y: M = X()")
}

case class C(x: Int)
val f: DummyImplicit ?=> Int = 1
def g(x: Int): DummyImplicit ?=> Int = x
def h(b: DummyImplicit ?=> Int): Int = b
def u(using DummyImplicit): Int = 1

inline def late: List[Boolean] = List(
  typeChecks("val i: Int = f"), typeChecks("g(1) + 1"), typeChecks("h(1)"),
  typeChecks("val k: DummyImplicit ?=> Int = 1"), typeChecks("val k: Int => C = C"), typeChecks("val i: Int = u")
)
transparent inline def early: List[Boolean] = List(
  typeChecks("val i: Int = f"), typeChecks("g(1) + 1"), typeChecks("h(1)"),
  typeChecks("val k: DummyImplicit ?=> Int = 1"), typeChecks("val k: Int => C = C"), typeChecks("val i: Int = u")
)

def two(using DummyImplicit)(using Int): Int = 2
def poly[T](using DummyImplicit): List[T] = Nil
def text(using DummyImplicit): String = ""
class Token
def token(using Token): Int = 3
def withToken(b: Token ?=> Int): Int = b(using new Token)
inline def methods: List[Boolean] = List(
  typeChecks("h(u)"), typeChecks("h({ u })"), typeChecks("h(if true then u else u)"), typeChecks("h(two)"), typeChecks("h(text)"),
  typeChecks("val k: DummyImplicit ?=> List[Int] = poly"), typeChecks("withToken(token)"), typeChecks("withToken(u)"),
  typeChecks("val k: (Token, Int) ?=> Int = token"), typeChecks("val k: Token => Int = token"), typeChecks("val k: Token ?=> Int = 1")
)

@main def aftertyperadapts(): Unit =
  println(Outer.Inner.run)
  println(Outer.Inner.direct)
  println(Plain.check)
  println(late)
  println(early)
  println(methods)
