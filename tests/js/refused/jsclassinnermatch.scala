// refused: a nested JS class
import scala.scalajs.js

class Box {
  class In extends js.Object
  def test(x: Any): Boolean = x match {
    case _: In => true
    case _     => false
  }
}
