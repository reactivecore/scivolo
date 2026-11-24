// refused: a nested or local non-native JS class on Scala.js
import scala.scalajs.js

class Outer {
  class Inner extends js.Object {
    def x: Int = 1
  }
}

object Main {
  def main(args: Array[String]): Unit = println(new Outer())
}
