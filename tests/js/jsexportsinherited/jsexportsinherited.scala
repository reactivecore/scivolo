import scala.scalajs.js
import scala.scalajs.js.annotation.*

trait Named {
  @JSExport
  def name: String = "named"
  @JSExport
  def greet(x: Int): String = s"hi $x"
}

class Base {
  @JSExport
  def base(): Int = 1
  @JSExport
  def twice(x: Int): Int = x * 2
}

class Impl extends Base with Named {
  @JSExport
  def own(): Int = 2
  override def base(): Int = 5
  @JSExport
  def twice(s: String): String = s + s
}

class Plain extends Named

object Main {
  def main(args: Array[String]): Unit = {
    val d = (new Impl).asInstanceOf[js.Dynamic]
    println(d.name)
    println(d.greet(3))
    println(d.base())
    println(d.own())
    println(d.twice(4))
    println(d.twice("ab"))
    val p = (new Plain).asInstanceOf[js.Dynamic]
    println(p.name)
    println(p.greet(1))
  }
}
