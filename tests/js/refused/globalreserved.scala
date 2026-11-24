// refused: globalreserved.scala:5:66: Invalid selection in the global scope of the reserved identifier name `class`.
import scala.scalajs.js

object Globalreserved {
  def main(args: Array[String]): Unit = println(js.Dynamic.global.`class`)
}
