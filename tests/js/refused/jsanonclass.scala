// refused: a nested JS class on Scala.js
import scala.scalajs.js

object Main {
  def main(args: Array[String]): Unit = {
    val o = new js.Object {
      val x = 1
    }
    println(o.asInstanceOf[js.Dynamic].x)
  }
}
