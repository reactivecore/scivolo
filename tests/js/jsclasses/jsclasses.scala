import scala.scalajs.js

class Counter(start: Int) extends js.Object {
  var count: Int = start
  val label: String = "c" + start
  def inc(by: Int): Int = {
    count += by
    count
  }
  def twice: Int = count * 2
}

object Jsclasses {
  def main(args: Array[String]): Unit = {
    val c = new Counter(3)
    println(c.inc(2))
    println(c.count)
    println(c.label)
    println(c.twice)
    c.count = 10
    println(c.twice)
  }
}
