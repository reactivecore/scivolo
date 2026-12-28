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

@main def givenextensionargs(): Unit = {
  println(List(A1().foo("a"), A1().foo(1), A1().foo(List(1)), A1().two("a")("b"), A1().ov("a"), A1().ov(true)))
  println(List(A1()("a"), A1()(1), A1().count("a"), A1().made("a"), A1().made(1)))
  println(List(A1()).map(_.foo { val y = "block"; y }))
  println(List(Generic.s, Converted.s, ConvertedValue.s, InnerConversion.s, InnerExtension.I.s))
}
