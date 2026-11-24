import scala.scalajs.js
import scala.scalajs.js.annotation._

object Globals {
  @js.native
  @JSGlobal("parseInt")
  def parseInt(s: String, radix: Int = 10): Int = js.native

  @js.native
  @JSGlobal
  def isNaN(d: Double): Boolean = js.native

  @js.native
  @JSGlobal("Math.random")
  def random(): Double = js.native

  @js.native
  @JSGlobal("Math.E")
  def e: Double = js.native

  @js.native
  @JSGlobal("Math.PI")
  val pi: Double = js.native
}

object Members {
  def main(args: Array[String]): Unit = {
    println(Globals.parseInt("42"))
    println(Globals.parseInt("ff", 16))
    println(Globals.isNaN(0.0 / 0.0))
    println(Globals.random() < 1)
    println(Globals.e > 2)
    println(Globals.pi > 3)
  }
}
