import scala.scalajs.js

class Outer(val x: Int) extends js.Object {
  class Inner(val z: Int) extends js.Object {
    def sum(): Int = x + z
  }
}

object Main {
  def main(args: Array[String]): Unit = {
    lazy val lz = new Outer(7)
    println(new lz.Inner(1).sum())
    class Sub extends lz.Inner(2)
    println(new Sub().sum())
  }
}
