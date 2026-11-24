// refused: a secondary constructor of a non-native JS class on Scala.js
import scala.scalajs.js

class Range(val from: Int, val to: Int) extends js.Object {
  def this(to: Int) = this(0, to)
}

object Main {
  def main(args: Array[String]): Unit = println(new Range(3).to)
}
