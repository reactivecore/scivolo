import scala.scalajs.js
import scala.scalajs.js.annotation._

@js.native
@JSGlobal("Array")
class Native extends js.Object {
  def push(x: Unit, y: Unit = js.native): Int = js.native
}

class Defaults extends js.Object {
  var count = 0
  def unitParam(x: Unit, y: Unit = { count += 1; () }): Int = count
  def mixed(x: Int, y: Unit = ()): Int = x
}

object DefaultsMod extends js.Object {
  var count = 0
  def unitParam(x: Unit, y: Unit = { count += 1; () }): Int = count
}

object Jsunitdefaults {
  def main(args: Array[String]): Unit = {
    val n = new Native
    println(n.push(()))
    println(n.push((), ()))
    val d = new Defaults
    println(d.unitParam(()))
    println(d.unitParam((), ()))
    println(d.count)
    println(d.mixed(3))
    println(DefaultsMod.unitParam(()))
    println(DefaultsMod.count)
  }
}
