import scala.scalajs.js
import scala.scalajs.js.annotation.*

class Plain extends exportslib.Named

class Impl extends exportslib.Base with exportslib.Named {
  @JSExport
  def own(): Int = 2
  override def base(): Int = 5
  @JSExport
  def twice(s: String): String = s + s
}

object Main {
  def main(args: Array[String]): Unit = {
    val p = (new Plain).asInstanceOf[js.Dynamic]
    println(p.hi())
    println(p.greet(4))
    println(p.size)
    val d = (new Impl).asInstanceOf[js.Dynamic]
    println(d.hi())
    println(d.base())
    println(d.own())
    println(d.twice(3))
    println(d.twice("ab"))
    println(d.size)
  }
}
