import scala.scalajs.js
import scala.scalajs.js.annotation.*

class Meter(val v: Double) extends AnyVal

class Dist(m: Meter, val k: Int = 1) extends js.Object {
  val v: Double = m.v
  def get: Double = v * k
  def pick(x: Meter): String = "meter " + x.v
  def pick(x: String): String = "string " + x
  def pick(x: Meter, y: Meter): String = "two " + (x.v + y.v)
}

trait Opts extends js.Object {
  val len: js.UndefOr[Meter] = js.undefined
}

object Lib {
  @JSExportTopLevel("half")
  def half(m: Meter): Meter = new Meter(m.v / 2)
}

object Main {
  def main(args: Array[String]): Unit = {
    val d = new Dist(new Meter(2), 3)
    println(d.get)
    println(d.v)
    println(d.pick(new Meter(1)))
    println(d.pick("s"))
    println(d.pick(new Meter(1), new Meter(2)))
    val dyn = d.asInstanceOf[js.Dynamic]
    println(dyn.pick(new Meter(4).asInstanceOf[js.Any]))
    println(dyn.pick("t"))
    val o = new Opts { override val len = new Meter(9) }
    println(o.len.map(_.v).getOrElse(0.0))
    val e = new Opts {}
    println(e.len.isDefined)
    println(Lib.half(new Meter(8)).v)
    val g = new Dist(new Meter(5))
    println(g.get)
  }
}
