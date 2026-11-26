// refused: 6:12: Values of types scala.scalajs.js.Dynamic and Int cannot be compared with == or !=
import scala.scalajs.js

object Main {
  def main(args: Array[String]): Unit = {
    val a = js.Dynamic.global.x == 1
    val b = js.Dynamic.global.y != "a"
  }
}
