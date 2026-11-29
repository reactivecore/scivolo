//> using options -Werror
import scala.scalajs.js
import scala.scalajs.js.annotation.*

object Names {
  val a = "Hello"
  val sym = js.Symbol("bar")
}

object D1 extends js.Object {
  val a = js.Symbol("foo")

  @JSName(a) // warn
  def foo: Int = 1

  @JSName(Names.sym) // ok
  def bar: Int = 2

  @JSName(Names.a) // error
  def baz: Int = 3
}

@js.native
@JSGlobal
object E1 extends js.Object {
  val a: js.Symbol = js.native

  @JSName(a) // ok
  def foo: Int = js.native
}
