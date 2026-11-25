import scala.scalajs.js

class Holder(val base: Int) {
  object Conf extends js.Object {
    val level: Int = base + 1
    def describe(): String = "conf " + level
  }
}

object Main {
  def main(args: Array[String]): Unit = {
    val h = new Holder(4)
    println(h.Conf.level)
    println(h.Conf.describe())
    object Local extends js.Object {
      def v: Int = 3
    }
    println(Local.v)
  }
}
