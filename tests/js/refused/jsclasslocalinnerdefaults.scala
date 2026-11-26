// refused: a default argument of a nested class's constructor on Scala.js
import scala.scalajs.js

object Main {
  def nested(): Any = {
    class Out {
      class In(val x: Int = 5) extends js.Object
    }
    val o = new Out
    new o.In()
  }

  def main(args: Array[String]): Unit =
    println(nested().asInstanceOf[js.Dynamic].x)
}
