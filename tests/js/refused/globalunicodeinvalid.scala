// refused: 6:43: Selecting a field of the global scope whose name is not a valid JavaScript identifier is not allowed.
import scala.scalajs.js

object Main {
  def main(args: Array[String]): Unit =
    println(js.Dynamic.global.selectDynamic("price€"))
}
