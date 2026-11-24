import scala.scalajs.js
import scala.scalajs.js.annotation.JSGlobal

@js.native
@JSGlobal("Date")
class Moment(ms: Double = js.native) extends js.Object {
  def getTime(): Double = js.native
}

object Jsdefaults {
  @js.native
  @JSGlobal("parseInt")
  def parseInt(s: String, radix: Int = js.native): Int = js.native

  def main(args: Array[String]): Unit = {
    println(new Moment(1000.0).getTime())
    println(new Moment().getTime() > 0)
    println(parseInt("17"))
    println(parseInt("17", 8))
  }
}
