// refused: a @JSExport of a class or object on Scala.js
import scala.scalajs.js.annotation.*

object Outer {
  @JSExport
  object Inner {
    @JSExport def f: Int = 1
  }
}
