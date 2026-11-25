import scala.scalajs.js
import scala.scalajs.js.annotation.*

class Impl extends js.Object with Cfg {
  def f(x: Int): Int = x
}

trait Cfg extends js.Object {
  val a: js.UndefOr[Int] = js.undefined
  var b: js.UndefOr[String] = js.undefined
  def f(x: Int): Int
}

class Widget extends js.Object {
  def handler(n: Int): js.Object = new js.Object {
    def run(): Int = n + size
    val tags = js.Array("a", "b")
  }
  def size: Int = 2
}

@js.native
@JSGlobal("Date")
class JSDate(ms: Double) extends js.Object {
  def getTime(): Double = js.native
}

object Main {
  def main(args: Array[String]): Unit = {
    val i = new Impl
    println(i.a)
    println(i.b)
    println(i.f(2))
    val c = new Cfg {
      override val a = 3
      def f(x: Int): Int = x * 3
      def f(s: String): String = s + s
    }
    println(c.a)
    println(c.f(2))
    println(c.asInstanceOf[js.Dynamic].f("ab"))
    val h = new Widget().handler(5).asInstanceOf[js.Dynamic]
    println(h.run())
    println(h.tags.length)
    val d = new JSDate(1000) {
      def twice(): Double = getTime() * 2
    }
    println(d.asInstanceOf[js.Dynamic].twice())
    val objs = js.Array(1, 2, 3).map((x: Int) => new js.Object { val v = x * 10 })
    println(objs(2).asInstanceOf[js.Dynamic].v)
  }
}
