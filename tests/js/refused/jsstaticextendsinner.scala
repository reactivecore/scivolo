// refused: a static JS class extending an inner JS class on Scala.js
import scala.scalajs.js

class Outer(val x: Int) extends js.Object {
  class Inner(val z: Int) extends js.Object {
    def sum(): Int = x + z
  }
}

object Holder {
  val o = new Outer(7)
  class FromHolder extends o.Inner(1)
}

object Main {
  def main(args: Array[String]): Unit = {
    println(new Holder.FromHolder().sum())
  }
}
