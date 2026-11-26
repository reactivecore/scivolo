// refused: 10:25: The SAM or apply method for a js.ThisFunction must have a leading non-varargs parameter
import scala.scalajs.js

trait OnlyRest extends js.ThisFunction {
  def apply(xs: Int*): Int
}

object Main {
  def main(args: Array[String]): Unit = {
    val f: OnlyRest = xs => xs.sum
    println(f)
  }
}
