// refused: 4:11: Classes and objects extending js.Any may not have a case modifier
import scala.scalajs.js

case class Point(x: Int) extends js.Object

object Main {
  def main(args: Array[String]): Unit = println(Point(1).x)
}
