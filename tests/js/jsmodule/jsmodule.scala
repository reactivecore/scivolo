import scala.scalajs.js
import scala.scalajs.js.annotation.*

@js.native
@JSImport("./greeting.cjs", "greet")
def greet(name: String): String = js.native

@js.native
@JSImport("./greeting.cjs", JSImport.Namespace)
object Greeting extends js.Object {
  val punctuation: String = js.native
}

@js.native
@JSImport("./greeting.cjs", "Counter")
class Counter(start: Int) extends js.Object {
  def next(): Int = js.native
}

@JSExportTopLevel("Shape")
class Shape(val sides: Int) extends js.Object {
  def describe(): String = s"$sides sides"
}

object Jsmodule {
  @JSExportTopLevel("hello")
  def hello(name: String): String = greet(name) + Greeting.punctuation

  @JSExportTopLevel("count")
  def count(start: Int): Int = {
    val c = new Counter(start)
    c.next()
    c.next()
  }

  @JSExportTopLevel("version")
  val version: String = "1.0"

  @JSExportTopLevel("twice", "other")
  def twice(n: Int): Int = n * 2
}
