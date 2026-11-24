import scala.scalajs.js

object Jsdynamic {
  def main(args: Array[String]): Unit = {
    js.Dynamic.global.console.log("x")
    val c = js.Dynamic.global.console
    c.log("y", 1, true)
    val d = js.Dynamic.global.Date
    println(d.now().asInstanceOf[Double] > 0)
    val o: js.Dynamic = js.JSON.parse("{\"a\":1}")
    o.b = "two"
    println(js.JSON.stringify(o))
    println(o.selectDynamic("a"))
    val date = js.Dynamic.newInstance(js.Dynamic.global.Date)(0)
    println(date.getTime())
    date.answer = 42
    println(date.answer)
    val lit = js.Dynamic.literal(a = 1, b = "two")
    lit.c = true
    println(js.JSON.stringify(lit))
    println(js.Dynamic.literal("x" -> 1).x)
  }
}
