// refused: a generic local JS class on Scala.js
import scala.scalajs.js

object Main {
  def main(args: Array[String]): Unit = {
    class Local[T](val t: T) extends js.Object {
      def x: Int = 1
    }
    println(new Local[Int](1).x)
  }
}
