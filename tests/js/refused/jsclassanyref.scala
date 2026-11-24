// refused: 4:6: Non-native JS classes and objects cannot directly extend AnyRef. They must extend a JS class (native or not).
import scala.scalajs.js

class Handle extends js.Any

object Main {
  def main(args: Array[String]): Unit = println(new Handle)
}
