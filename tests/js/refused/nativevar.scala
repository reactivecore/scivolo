// refused: 6:2: @js.native is not allowed on vars, lazy vals and setter defs
import scala.scalajs.js
import scala.scalajs.js.annotation.JSGlobal

object Nativevar {
  @js.native
  @JSGlobal("counter")
  var counter: Int = js.native

  def main(args: Array[String]): Unit = println(counter)
}
