import scala.scalajs.js.annotation.*

trait Named {
  @JSExport
  def name: String = "named"
  @JSExport
  def greet(x: Int): String = s"hi $x"
}

class Base {
  @JSExport
  def base(): Int = 1
  @JSExport
  def twice(x: Int): Int = x * 2
}
