// refused: 6:6: Conflicting properties and methods for A::Literal(a).
import scala.scalajs.js
import scala.scalajs.js.annotation.JSName

class A extends js.Object {
  def a: Int = 1
  @JSName("a")
  def b(x: Int): Int = x
}
