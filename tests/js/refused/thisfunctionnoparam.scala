// refused: 10:23: The SAM or apply method for a js.ThisFunction must have a leading non-varargs parameter
import scala.scalajs.js

trait NoThis extends js.ThisFunction {
  def apply(): Int
}

object Main {
  def main(args: Array[String]): Unit = {
    val f: NoThis = () => 1
    println(f)
  }
}
