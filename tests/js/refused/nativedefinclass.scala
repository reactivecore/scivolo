// refused: 6:2: @js.native vals and defs can only appear in static Scala objects
import scala.scalajs.js
import scala.scalajs.js.annotation.JSGlobal

class Nativedefinclass {
  @js.native
  @JSGlobal("parseInt")
  def parseInt(s: String): Int = js.native
}

object Main {
  def main(args: Array[String]): Unit = println(new Nativedefinclass().parseInt("1"))
}
