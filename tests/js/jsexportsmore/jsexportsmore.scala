import scala.scalajs.js
import scala.scalajs.js.annotation.*

class Param(@JSExport val x: Int, @JSExport("why") var y: String)

class Box[T](v: T) {
  @JSExport def get: T = v
  @JSExport def map(f: js.Function1[T, T]): Box[T] = new Box(f(v))
}

abstract class Shape {
  @JSExport def area: Double
  @JSExport def describe(): String = "shape " + area
}

class Square(s: Double) extends Shape {
  def area: Double = s * s
}

class Sub extends Param(1, "a") {
  @JSExport def extra: Int = 2
}

@JSExportAll
object Util {
  def inc(x: Int): Int = x + 1
  val name = "util"
  lazy val lz = 5
}

@JSExportTopLevel("Util")
object UtilHolder {
  @JSExport val util = Util
}

object Main {
  def main(args: Array[String]): Unit = {
    val p = new Param(1, "a").asInstanceOf[js.Dynamic]
    println(p.x)
    p.why = "b"
    println(p.why)
    val b = new Box(3).asInstanceOf[js.Dynamic]
    println(b.get)
    val f: js.Function1[Int, Int] = (x: Int) => x * 10
    println(b.map(f).get)
    val sq = new Square(2).asInstanceOf[js.Dynamic]
    println(sq.area)
    println(sq.describe())
    val s = new Sub().asInstanceOf[js.Dynamic]
    println(s.x)
    println(s.extra)
    val u = Util.asInstanceOf[js.Dynamic]
    println(u.inc(1))
    println(u.name)
    println(u.lz)
  }
}
