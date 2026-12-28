import scala.language.implicitConversions

/** Extension methods of implicit values called where the arguments do not fit the member of the
  * receiver, or what the member gives.
  */
trait N[T] { def n: String }
given ints: N[Int] = new N[Int] { def n = "ints" }

class F1 { def apply(i: Int): String = "F1" }
class A1 {
  def foo(i: Int): String = "A1"
  def two(i: Int)(j: Int): String = "A1.two"
  def ov(i: Int): String = "ov int"
  def ov(b: Boolean): String = "ov boolean"
  def apply(i: Int): String = "A1.apply"
  def made: F1 = F1()
  val count = 3
}
class B1 { def foo(s: String): String = "B1" }

given ops: AnyRef with {
  extension (a: A1) {
    def foo(s: String): String = "ops " + s
    def foo(l: List[Int], i: Int = 3): String = s"list $i"
    def two(s: String)(t: String): String = "ops.two " + s + t
    def ov(s: String): String = "ops.ov " + s
    def apply(s: String): String = "ops.apply " + s
    def count(s: String): String = "ops.count " + s
  }
  extension (f: F1) def apply(s: String): String = "F1 ops " + s
}

object Generic {
  class C { def foo(i: Int): String = "C" }
  class Ops[T] { extension (a: T) def foo(s: String)(using n: N[Int]): String = "generic " + s + n.n }
  given gen: [T] => Ops[T] = Ops[T]()
  val s = C().foo("a")
}
object Converted {
  class C
  implicit def c(x: C): A1 = A1()
  val s = C().foo("a")
}
object ConvertedValue {
  class Text { def apply(s: String): String = "Text" }
  class Number { def apply(i: Int): String = "Number" }
  class Page { def text: Text = Text(); val title: Text = Text() }
  implicit def c(t: Text): Number = Number()
  val s = Page().text(1) + Page().title(1) + Page().text("a")
}
object InnerConversion { implicit def c(x: A1): B1 = B1(); val s = A1().foo("a") }
object InnerExtension {
  implicit def c(x: A1): B1 = B1()
  object I { given inner: AnyRef with { extension (a: A1) def foo(s: String): String = "inner " + s }; val s = A1().foo("a") }
}

/** A conversion in scope before an extension method of a companion, where the member starts with a
  * `using` clause.
  */
object UsingFirst {
  class C { def foo(b: Boolean): String = "C" }
  object C { extension (c: C) def foo(using N[Int])(f: Int => Int): String = "companion" }
  class Ops {
    def foo(using n: N[Int])(f: Int => Int): String = "Ops " + n.n + f(1)
    def bar(using n: N[Int]): F1 = F1()
  }
  class D { def bar(b: Boolean): String = "D" }
  object Views { implicit def ops(c: C): Ops = Ops(); implicit def ops(d: D): Ops = Ops() }
  import Views.ops
  val typed = (x: Int) => x + 1
  val s = C().foo((x: Int) => x) + C().foo(typed) + C().foo(x => x) + D().bar(1)
}

/** Conversions in scope whose member needs its default argument, before a conversion of the companion:
  * only a member without type parameters and `using` clauses is matched with its default arguments.
  */
object DefaultArguments {
  class C(val s: String)
  object C { implicit def outer(c: C): Outer = Outer() }
  class Outer {
    def using1(s: String): String = "outer1 "
    def poly(s: String): String = "outer2 "
    def after(s: String): String = "outer3 "
    def plain(s: String): String = "outer4 "
  }
  class Inner {
    def using1(using N[Int])(s: String, i: Int = 7): String = "inner1 "
    def poly[T](t: T, i: Int = 7): String = "inner2 "
    def after(s: String, i: Int = 7)(using N[Int]): String = "inner3 "
    def plain(s: String, i: Int = 7): String = "inner4 "
  }
  class Own extends C("") {
    def using1(b: Boolean): String = "own"
    def poly(b: Boolean): String = "own"
    def after(b: Boolean): String = "own"
    def plain(b: Boolean): String = "own"
  }
  object Views { implicit def inner(c: Own): Inner = Inner() }
  import Views.inner
  val omitted = Own().using1("a") + Own().poly("a") + Own().after("a") + Own().plain("a")
  val passed = Own().using1("a", 1) + Own().poly("a", 1) + Own().after("a", 1) + Own().plain("a", 1)
}

/** A conversion to a class whose private parameter hides the inherited member selected. */
object HiddenByPrivate {
  class M(val n: String)
  class M2(n: String) extends M("inherited " + n) { def size: Int = n.length }
  object Plain { implicit def c(i: Int): M2 = M2("plain"); val s = 1.n }
  object Expanded { implicit transparent inline def c(i: Int): M = M2("expanded"); val s = 1.n }
}

@main def givenextensionargs(): Unit = {
  println(List(A1().foo("a"), A1().foo(1), A1().foo(List(1)), A1().two("a")("b"), A1().ov("a"), A1().ov(true)))
  println(List(A1()("a"), A1()(1), A1().count("a"), A1().made("a"), A1().made(1)))
  println(List(A1()).map(_.foo { val y = "block"; y }))
  println(List(Generic.s, Converted.s, ConvertedValue.s, InnerConversion.s, InnerExtension.I.s))
  println(List(UsingFirst.s, HiddenByPrivate.Plain.s, HiddenByPrivate.Expanded.s))
  println(List(DefaultArguments.omitted, DefaultArguments.passed))
}
