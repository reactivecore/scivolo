import scala.scalajs.js
import scala.scalajs.js.annotation.*

class Base extends js.Object {
  def show(x: Int): String = "int " + x
  def size: Int = 1
  var label: String = "b"
}

class Derived extends Base {
  def show(x: String): String = "string " + x
  def show(x: Int, y: Int): String = "two " + (x + y)
}

@js.native
@JSGlobal("Date")
class NativeDate extends js.Object {
  def getTime(): Double = js.native
}

class MyDate extends NativeDate {
  def getTime(x: Int): Double = x.toDouble
}

object Main {
  def main(args: Array[String]): Unit = {
    val d = new Derived()
    println(d.show("a"))
    println(d.show(1))
    println(d.show(1, 2))
    val dyn = d.asInstanceOf[js.Dynamic]
    println(dyn.show(3))
    println(dyn.show("x"))
    val md = new MyDate()
    println(md.getTime(5))
    println(md.getTime() > 0)
  }
}
