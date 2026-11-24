// refused: jstraittest.scala:10:26: isInstanceOf[Point] not supported because it is a JS trait
import scala.scalajs.js

@js.native
trait Point extends js.Object

object Jstraittest {
  def main(args: Array[String]): Unit = {
    val o: Any = new js.Object
    println(o.isInstanceOf[Point])
  }
}
