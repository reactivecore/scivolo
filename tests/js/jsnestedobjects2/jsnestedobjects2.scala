import scala.scalajs.js

class Outer(val tag: String) {
  class A(val x: Int) extends js.Object {
    def show(): String = tag + x
  }
  object O extends A(7) {
    override def show(): String = "O" + super.show()
  }
}

object Main {
  def main(args: Array[String]): Unit = {
    val o = new Outer("t")
    println(o.O.show())
    println(o.O.x)
  }
}
