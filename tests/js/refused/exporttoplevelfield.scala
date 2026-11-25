// refused: a @JSExportTopLevel of a final field on Scala.js
import scala.scalajs.js.annotation.*

object Api {
  @JSExportTopLevel("answer") final val answer = 42
}
