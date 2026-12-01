import scala.scalajs.js

class P(val a: Int) extends js.Object
class C(a: Int) extends P(a) {
  def twice(): Int = a * 2
}

class Outer extends js.Object {
  class Inner(val a: Int) extends js.Object
  class Sub(a: Int) extends Inner(a) {
    def twice(): Int = a * 2
  }
}

object Main {
  def main(args: Array[String]): Unit = {
    println(new C(3).twice())
    val o = new Outer
    println(new o.Sub(4).twice())
    class Local(val c: Int) extends js.Object
    class LocalSub(c: Int) extends Local(c) {
      def thrice(): Int = c * 3
    }
    println(new LocalSub(5).thrice())
  }
}
