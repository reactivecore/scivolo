// refused: 9:16: The first argument to @JSImport must be a literal string.
import scala.scalajs.js
import scala.scalajs.js.annotation.JSImport

object Names {
  val module = "path"
}

@JSImport(Names.module, "sep")
@js.native
object Importmodule extends js.Object

object Main {
  def main(args: Array[String]): Unit = println(Importmodule)
}
