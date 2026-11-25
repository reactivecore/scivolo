// refused: 7:4: You may not export a local definition
import scala.scalajs.js.annotation.*

object Main {
  def main(args: Array[String]): Unit = {
    val n = 1
    @JSExport def w: Int = n
    println(w)
  }
}
