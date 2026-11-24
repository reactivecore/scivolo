// refused: 9:24: The second argument to @JSImport must be literal string or the JSImport.Namespace object.
import scala.scalajs.js
import scala.scalajs.js.annotation.JSImport

object Names {
  val name = "sep"
}

@JSImport("path", Names.name)
@js.native
object Importname extends js.Object

object Main {
  def main(args: Array[String]): Unit = println(Importname)
}
