// refused: @JSExportStatic vals and vars must be defined before any other val/var, and before any constructor statement.
import scala.scalajs.js
import scala.scalajs.js.annotation.*

class Shape extends js.Object

object Shape {
  val first: Int = 1
  @JSExportStatic val late: Int = 2
}
