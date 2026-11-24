// refused: overloads on a generic class of a non-native JS class on Scala.js
import scala.scalajs.js

class Printer extends js.Object {
  def show(x: List[Int]): String = "list " + x
  def show(x: Option[Int]): String = "option " + x
}

object Main {
  def main(args: Array[String]): Unit = println(new Printer().show(List(1)))
}
