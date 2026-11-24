// refused: overloaded methods of a non-native JS class on Scala.js
import scala.scalajs.js

class Printer extends js.Object {
  def show(x: Int): String = "int " + x
  def show(x: String): String = "string " + x
}

object Main {
  def main(args: Array[String]): Unit = println(new Printer().show(1))
}
