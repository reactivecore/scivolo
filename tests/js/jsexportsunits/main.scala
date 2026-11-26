import scala.scalajs.js
import scala.scalajs.js.annotation.*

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
