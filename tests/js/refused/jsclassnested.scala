// refused: a local non-native JS class or a nested JS object on Scala.js
import scala.scalajs.js

object Main {
  def main(args: Array[String]): Unit = {
    class Local extends js.Object {
      def x: Int = 1
    }
    println(new Local().x)
  }
}
