// refused: Only static objects may export their members to the top level
import scala.scalajs.js.annotation.*

class B {
  @JSExportTopLevel("f") def f(x: Int): Int = x
}
