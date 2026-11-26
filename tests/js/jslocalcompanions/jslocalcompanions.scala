import scala.scalajs.js

class Holder(val base: Int) {
  def make(u: Int): Any = {
    class L(val x: Int, val y: Int = base) extends js.Object {
      def sum: Int = x + y + u
    }
    object O extends L(2)
    println(O.sum)
    new L(1)
  }

  def lam(): () => Any = () => {
    class F(val x: Int = base) extends js.Object
    new F()
  }
}

object Main {
  def main(args: Array[String]): Unit = {
    val h = new Holder(5)
    println(h.make(10).asInstanceOf[js.Dynamic].sum)
    println(h.lam()().asInstanceOf[js.Dynamic].x)
  }
}
