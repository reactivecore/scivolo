import scala.scalajs.js
import scala.scalajs.js.annotation.*

@js.native
@JSGlobal("Math")
object JSMath extends js.Object {
  def max(a: Double, b: Double = js.native, c: Double = js.native): Double = js.native
}

class Local(val a: Int, val b: Int = 2, val c: Int = 3) extends js.Object

object Main {
  def main(args: Array[String]): Unit = {
    println(JSMath.max(a = 1, c = 5))
    println(JSMath.max(1, c = 7))
    println(new Local(a = 1, c = 9).c)
  }
}
