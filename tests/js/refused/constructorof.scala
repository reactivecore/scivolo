// refused: the Scala.js primitive `constructorOf`
import scala.scalajs.js
import scala.scalajs.js.annotation.JSGlobal

@js.native
@JSGlobal("Date")
class Constructorof extends js.Object

object Main {
  def main(args: Array[String]): Unit = println(js.constructorOf[Constructorof])
}
