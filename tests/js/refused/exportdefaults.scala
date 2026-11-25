// refused: In an exported method or constructor, all parameters with defaults must be at the end
import scala.scalajs.js.annotation.*

object C {
  @JSExport def bad(a: Int = 1, b: Int): Int = a
}
