import scala.scalajs.js

class Pt(val a: Int, val b: Int = 2) extends js.Object {
  def this(s: String) = this(s.length)
}

class Holder(val base: Int) {
  class Item(val x: Int, val y: Int = base * 2) extends js.Object {
    def this() = this(1)
  }
}

object Main {
  def main(args: Array[String]): Unit = {
    val p = new Pt("abc")
    println(p.a + p.b)
    println(new Pt(1).b)
    val h = new Holder(5)
    val i = new h.Item()
    println(i.x + i.y)
  }
}
