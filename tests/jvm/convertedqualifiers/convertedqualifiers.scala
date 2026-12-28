/** Calls whose qualifier is converted to have the member and once more when the member does not
  * take the arguments.
  */
import scala.language.implicitConversions

class A1 { def foo(i: Int) = "A1"; def bar(i: Int, j: Int) = "A1.bar"; def fun(f: Int => Int) = "A1.fun"; def gen[T](l: List[T]) = "A1.gen"; def none() = "A1.none"; def cur(i: Int)(j: Int) = "A1.cur" }
class B1 { def foo(s: String) = "B1"; def bar(s: String, j: Int) = "B1.bar"; def fun(f: (Int, Int) => Int) = "B1.fun"; def gen(l: String) = "B1.gen"; def none(s: String) = "B1.none"; def cur(i: String)(j: Int) = "B1.cur" }
class O1 { def over(i: Int) = "O1.Int"; def over(b: Boolean) = "O1.Boolean" }
class O2 { def over(s: String) = "O2.String"; def over(d: List[Int]) = "O2.List" }

object HK {
  trait Lo { implicit def b[A](x: A): B1 = B1() }
  object V extends Lo { implicit def a[F[_], A](x: F[A]): A1 = A1() }
}
object First {
  trait Lo { implicit def b[A](x: A): B1 = B1() }
  object V extends Lo { implicit def a[A](x: List[A]): A1 = A1() }
}
object Steps {
  implicit def one(x: Symbol): A1 = A1()
  implicit def two(x: A1): B1 = B1()
}
object Overs {
  implicit def one(x: Symbol): O1 = O1()
  implicit def two(x: O1): O2 = O2()
}
object Ext {
  implicit def one(x: Symbol): A1 = A1()
  extension (a: A1) def foo(s: String): String = "ext " + s
}
object Three {
  class C1 { def foo(d: Boolean) = "C1" }
  implicit def one(x: Symbol): A1 = A1()
  implicit def two(x: A1): B1 = B1()
  implicit def three(x: B1): C1 = C1()
  def errors = compiletime.testing.typeChecks("Symbol(\"s\").foo(true)")
}
object Values {
  class Foo { def apply(s: String) = "Foo" }
  class Two { def apply(s: String) = "Two"; def apply(l: List[Int]) = "Two.List" }
  class No
  class Bar { def apply(i: Int) = "Bar" }
  class X {
    def p: Foo = Foo()
    val v: Foo = Foo()
    var w: Foo = Foo()
    def two: Two = Two()
    def no: No = No()
    def text: String = "text"
    def num: Int = 1
    def end: No = No()
    def end(i: Int) = "X.end"
  }
  class Y {
    def p(b: Boolean) = "Y.p"
    def no(b: Boolean) = "Y.no"
    def text(b: Boolean) = "Y.text"
    def num(b: Boolean) = "Y.num"
    def end(b: Boolean) = "Y.end"
  }
  class X0
  implicit def foo(f: Foo): Bar = Bar()
  implicit def two(f: Two): Bar = Bar()
  implicit def no(n: No): Bar = Bar()
  implicit def one(x: X0): X = X()
  implicit def other(x: X): Y = Y()
}

def mk[T](t: T): T = t

@main def convertedqualifiers(): Unit = {
  val s = Symbol("s")
  locally {
    import HK.V.*
    println(List(1).foo(1))
    println(List(1).foo("a"))
    println(1.foo("a"))
    println(List(1).foo(mk(1)))
    println(List(1).foo { val x = "a"; x })
    println(List(1).bar("a", 1) + List(1).bar(1, 1))
    println(Option(1).foo("a"))
    println(Map(1 -> 2).foo("a"))
    println(Array(1).foo("a"))
    println("x".foo("a"))
    println(List(1).foo(s = "a"))
    println(List(1).foo(i = 1))
    println(List(1) foo "a")
  }
  locally {
    import First.V.*
    println(List(1).foo(1) + List(1).foo("a"))
    println(Nil.foo("a"))
    println(List(1).fun(x => x) + List(1).fun((x, y) => x))
    println(List(1).gen(List(1)) + List(1).gen("a"))
    println(List(1).cur(1)(1) + List(1).cur("a")(1))
    println(List(1).none() + List(1).none("a"))
  }
  locally {
    import Steps.{one, two}
    println(s.foo(1) + s.foo("a") + s.bar("a", 1))
    println(s.foo(List("a").head))
    val f: String => String = x => s.foo(x)
    println(f("a"))
  }
  locally {
    import Overs.{one, two}
    println(s.over(1) + s.over(true) + s.over("a"))
    println(s.over(List(1)))
    println(s.over(mk("a")))
  }
  locally {
    import Ext.*
    println(s.bar(1, 1) + s.foo("a"))
    println(s.foo(mk("a")))
  }
  println(Three.errors)
  values()
}

def values(): Unit = {
  import Values.{X, X0, foo, no, one, other, two}
  import compiletime.testing.typeChecks
  val (x, y) = (X(), X0())
  println(y.p("a") + y.p(1) + y.v(1) + y.w(1) + y.two("a") + y.two(1) + y.no(1))
  println(x.p("a") + x.p(1) + x.v(1) + x.w(1) + x.two("a") + x.two(1) + x.no(1))
  println(X0().p { val i = 1; i }.length)
  println(y.num(true) + x.num(true) + y.end(true) + x.end(true) + x.end(1))
  println(typeChecks("y.p(true)") || typeChecks("x.p(true)"))
  println(typeChecks("y.no(true)") || typeChecks("x.no(true)"))
  println(typeChecks("y.text(true)") || typeChecks("x.text(true)"))
}
