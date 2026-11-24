// refused: a native JS val of a Scala object on Scala.js
import scala.scalajs.js
import scala.scalajs.js.annotation.JSGlobal

object Nativeval {
  @js.native
  @JSGlobal("Math.PI")
  val pi: Double = js.native

  def main(args: Array[String]): Unit = println(pi > 3)
}
