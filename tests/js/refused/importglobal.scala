// refused: 7:7: The name of a JS global variable must be a valid JS identifier (got 'not-valid')
import scala.scalajs.js
import scala.scalajs.js.annotation.JSImport

@JSImport("path", "sep", "not-valid.sep")
@js.native
object Importglobal extends js.Object

object Main {
  def main(args: Array[String]): Unit = println(Importglobal)
}
