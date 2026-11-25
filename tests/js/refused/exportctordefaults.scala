// refused: a @JSExport of a constructor with default arguments on Scala.js
import scala.scalajs.js.annotation.*

object Outer {
  @JSExport
  class Inner(val x: Int = 1)
}
