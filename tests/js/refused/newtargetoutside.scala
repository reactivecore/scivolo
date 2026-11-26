// refused: 6:12: Illegal use of js.`new`.target.
import scala.scalajs.js

object Main {
  def main(args: Array[String]): Unit =
    println(js.`new`.target)
}
