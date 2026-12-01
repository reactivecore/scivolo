import scala.scalajs.js
import scala.scalajs.js.annotation.*

class A {
  @JSExport
  def foo(a: Int)(b: Int = 5)(c: Int = 7): Int = 1000 + a + b + c
  @JSExport
  def foo(a: Int, b: String): Int = 2
  @JSExport
  def foo(a: Int, b: Int, c: String): Int = 3
}

object Main {
  def main(args: Array[String]): Unit = {
    class B {
      @JSExport
      def bar(a: Int)(b: String = "asdf"): String = s"$a $b"
      @JSExport
      def bar(a: Int, b: Unit): String = "woot"
    }
    val a = (new A).asInstanceOf[js.Dynamic]
    println(a.foo(1))
    println(a.foo(1, 4))
    println(a.foo(1, 4, 5))
    println(a.foo(1, "foo"))
    println(a.foo(1, 2, "foo"))
    val b = (new B).asInstanceOf[js.Dynamic]
    println(b.bar(1))
    println(b.bar(2, "omg"))
    println(b.bar(1, ()))
  }
}
