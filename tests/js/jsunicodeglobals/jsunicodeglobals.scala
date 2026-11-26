import scala.scalajs.js
import scala.scalajs.js.annotation.JSGlobal

@js.native
@JSGlobal("ünïcode")
object Unicode extends js.Object {
  val tag: String = js.native
}

object Jsunicodeglobals {
  def main(args: Array[String]): Unit = {
    js.Dynamic.global.globalThis.updateDynamic("ünïcode")(js.Dynamic.literal(tag = "ok"))
    println(js.Dynamic.global.selectDynamic("ünïcode").tag)
    println(Unicode.tag)
    println(js.typeOf(js.Dynamic.global.selectDynamic("café_$1")))
  }
}
