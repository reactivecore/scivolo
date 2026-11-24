// refused: 9:14: Private methods in non-native JS classes cannot be overloaded. Use different names instead.
import scala.scalajs.js

class Box extends js.Object {
  def apply: Int = 1
  override def equals(that: Any): Boolean = true
  override def hashCode(): Int = 1
  private def p(x: Int): Int = x
  private def p(x: String): Int = 2
  private[Box] def q: Int = 3
}

object Main {
  def main(args: Array[String]): Unit = println(new Box)
}
