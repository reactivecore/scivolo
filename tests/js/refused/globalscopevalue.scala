// refused: Loading the global scope as a value (anywhere but as the left-hand-side of a `.`-selection) is not allowed.
import scala.scalajs.js

object Globalscopevalue {
  def main(args: Array[String]): Unit = {
    val g = js.Dynamic.global
    println(g)
  }
}
