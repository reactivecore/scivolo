// refused: You may not export a member of a subclass of js.Any
import scala.scalajs.js
import scala.scalajs.js.annotation.*

class A extends js.Object {
  @JSExport def f: Int = 1
}
