// refused: 9:44: The third argument to @JSImport, when present, must be a literal string.
import scala.scalajs.js
import scala.scalajs.js.annotation.JSImport

object Names {
  val fallback = "pathSep"
}

@JSImport("path", JSImport.Namespace, Names.fallback)
@js.native
object Importfallback extends js.Object

object Main {
  def main(args: Array[String]): Unit = println(Importfallback)
}
