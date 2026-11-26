import scala.scalajs.js

class Holder(val base: Int) extends js.Object {
  object Conf extends js.Object {
    val level: Int = base + 1
    def describe(): String = "conf " + level
  }
}

trait Named extends js.Object {
  val name: String
}

class Box extends js.Object {
  def make(): Any = new Named {
    val name: String = "anon"
  }
}

object Main {
  def main(args: Array[String]): Unit = {
    val h = new Holder(4)
    println(h.Conf.level)
    println(h.Conf.describe())
    println(h.asInstanceOf[js.Dynamic].Conf.level)
    println((new Box).make().asInstanceOf[Named].name)
  }
}
