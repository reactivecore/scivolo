import scala.scalajs.js
import scala.scalajs.js.annotation.*

object Syms {
  val sym1 = js.Symbol()
}

class A extends js.Object {
  @JSName(Syms.sym1)
  def foo(): Int = 1
}

class B extends A {
  @JSName("Syms$.sym1")
  override def foo(): Int = 2 // error
}
