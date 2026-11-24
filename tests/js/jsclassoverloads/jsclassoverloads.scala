import scala.scalajs.js

class Printer extends js.Object {
  def show(x: Int): String = "int " + x
  def show(x: String): String = "string " + x
  def show(x: Boolean): String = "boolean " + x
  def show(x: Double, y: Double): String = "pair " + (x + y)
  def show(): String = "none"
  def put(x: Any): String = "any " + x
  def put(x: Int, y: String): String = "two " + x + y
}

object Jsoverloads {
  def main(args: Array[String]): Unit = {
    val p = new Printer
    println(p.show(1))
    println(p.show("a"))
    println(p.show(true))
    println(p.show(1.5, 2))
    println(p.show())
    println(p.put("x"))
    println(p.put(1, "y"))
    val d = p.asInstanceOf[js.Dynamic]
    println(d.show(7))
    try println(d.show(2.5))
    catch { case e: js.JavaScriptException => println("no overload") }
  }
}
