// refused: 9:29: non-trait class type required but Constructorof found
import scala.scalajs.js

@js.native
trait Constructorof extends js.Object

object Main {
  def main(args: Array[String]): Unit =
    println(js.constructorOf[Constructorof])
}
