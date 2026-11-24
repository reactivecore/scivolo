// refused: nativedefbody.scala:8:33: @js.native members may only call js.native.
import scala.scalajs.js
import scala.scalajs.js.annotation.JSGlobal

object Nativedefbody {
  @js.native
  @JSGlobal("parseInt")
  def parseInt(s: String): Int = 1

  def main(args: Array[String]): Unit = println(parseInt("1"))
}
