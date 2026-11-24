import scala.scalajs.js
import scala.scalajs.js.annotation._

@js.native
@JSGlobal("Date")
class MyDate(ms: Double) extends js.Object {
  def getTime(): Double = js.native
  def getUTCFullYear(): Int = js.native
}

@js.native
@JSGlobal
object Math extends js.Object {
  def max(a: Int, b: Int): Int = js.native
  val PI: Double = js.native
}

@js.native
@JSGlobal("JSON")
object Json extends js.Object {
  def stringify(o: js.Any): String = js.native
  @JSName("parse")
  def parseIt(s: String): js.Dynamic = js.native
}

@js.native
trait Point extends js.Object {
  val x: Int = js.native
  var y: Int = js.native
}

object Native {
  def main(args: Array[String]): Unit = {
    val d = new MyDate(0)
    println(d.getTime())
    println(d.getUTCFullYear())
    println(Math.max(3, 9))
    println(Math.PI > 3)
    val p = Json.parseIt("{\"x\":1,\"y\":2}").asInstanceOf[Point]
    p.y = p.x + 5
    println(Json.stringify(p))
    println(d.isInstanceOf[MyDate])
    val o: Any = p
    println(o.isInstanceOf[js.Date])
    println(js.Dynamic.global.Math.min(1, 2))
    println(d == p)
    val obj = new js.Object
    val arr = new js.Array[Int]
    arr.push(1, 2)
    println(arr.length + js.Object.keys(obj).length)
    val big = js.BigInt("5") + js.BigInt("7")
    println(big.toString())
    val dd = js.Dynamic.newInstance(js.Dynamic.global.Date)(0)
    println(js.Dynamic.global.Number(dd))
  }
}
