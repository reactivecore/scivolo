import scala.scalajs.js

class Outer(val tag: String) {
  class A(val x: Int) extends js.Object {
    def show(): String = tag + x
  }
  class B(y: Int) extends A(y * 2) {
    override def show(): String = "B" + super.show()
  }
  def make(n: Int): A = new B(n)
}

object Main {
  def main(args: Array[String]): Unit = {
    val o = new Outer("t")
    println(o.make(3).show())
    def local(k: Int): js.Object = {
      class L extends js.Object { val v = k }
      class M extends L { val w = k + 1 }
      new M
    }
    println(local(4).asInstanceOf[js.Dynamic].w)
  }
}
