import scala.scalajs.js
import scala.scalajs.js.annotation.JSGlobal

@js.native
@JSGlobal("Date")
class JDate(year: Int, month: Int, day: Int = js.native) extends js.Object {
  def getFullYear(): Int = js.native
}

@js.native
@JSGlobal("Math")
object JMath2 extends js.Object {
  def max(a: Double, b: Double = js.native, c: Double = js.native): Double = js.native
}

class Point(val x: Int = 1, val y: Int = 2) extends js.Object

abstract class Opts extends js.Object {
  def run(a: String, b: Int = 0): String
}

object Namedargs2 {
  def side(s: String): Int = { println(s); s.length }

  def main(args: Array[String]): Unit = {
    println(new JDate(day = 3, month = side("m"), year = 2020).getFullYear())
    println(JMath2.max(c = side("c").toDouble, a = side("aa").toDouble))
    val p = new Point(y = side("yyy"))
    println(p.x + p.y)
    val o = new Opts { def run(a: String, b: Int = 0): String = a * b }
    println(o.run(b = side("bb"), a = "z"))
  }
}
