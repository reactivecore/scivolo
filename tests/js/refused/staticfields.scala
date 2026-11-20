// refused: a @static field on Scala.js
import scala.annotation.static

class Staticfields

object Staticfields {
  @static val base: Int = "abcd".length
  @static var count: Int = 0

  def main(args: Array[String]): Unit = {
    count = base + 1
    count += 1
    println(count)
  }
}
