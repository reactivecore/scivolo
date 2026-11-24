// refused: 7:3: Native JS definitions named 'apply' must have an explicit name in @JSImport
import scala.scalajs.js
import scala.scalajs.js.annotation.JSImport

object Importapply {
  @js.native
  @JSImport("path")
  def apply(p: String): String = js.native

  def main(args: Array[String]): Unit = println(apply("x"))
}
