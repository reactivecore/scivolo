// refused: 7:3: Native JS definitions with a name ending in '_=' must have an explicit name in @JSImport
import scala.scalajs.js
import scala.scalajs.js.annotation.JSImport

object Importsetter {
  @js.native
  @JSImport("path")
  def sep_=(p: String): Unit = js.native

  def main(args: Array[String]): Unit = ()
}
