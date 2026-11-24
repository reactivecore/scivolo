// refused: jsnativestub.scala:5:15: js.native may only be used as stub implementation in facade types
import scala.scalajs.js

object Jsnativestub {
  def f: Int = js.native

  def main(args: Array[String]): Unit = println(f)
}
