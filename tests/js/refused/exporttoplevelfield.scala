// refused: a @JSExportTopLevel of a field on Scala.js
import scala.scalajs.js.annotation.*

object Api {
  @JSExportTopLevel("answer") val answer: Int = 42
}
