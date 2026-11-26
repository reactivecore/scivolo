import scala.scalajs.js.annotation.JSExportTopLevel

object Globals {
  @JSExportTopLevel("greet")
  def greet(name: String): String = s"hello $name"

  @JSExportTopLevel("answer")
  val answer: Int = 42
}
