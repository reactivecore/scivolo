import scala.scalajs.js

class Base(val tag: String) extends js.Object

class Owner(val name: String) {
  def build(n: Int): js.Object = {
    class Named(val x: Int) extends Base("named") {
      def show(): String = name + ":" + x + ":" + n + ":" + tag
    }
    new Named(n * 2)
  }
}

object Main {
  def main(args: Array[String]): Unit = {
    val k = 7
    var count = 0
    class Local(val z: Int) extends js.Object {
      count += 1
      def plus(): Int = z + k
    }
    println(new Local(1).plus())
    println(new Local(40).plus())
    println(count)
    val named = new Owner("o").build(3)
    println(named.asInstanceOf[js.Dynamic].show())
    class Plain extends js.Object {
      val v = "plain"
    }
    println(new Plain().v)
  }
}
