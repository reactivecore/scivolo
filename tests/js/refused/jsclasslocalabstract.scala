// refused: 6:19: Implementation restriction: local JS classes cannot be abstract
import scala.scalajs.js

object Main {
  def f(): Any = {
    abstract class L extends js.Object
    1
  }
}
