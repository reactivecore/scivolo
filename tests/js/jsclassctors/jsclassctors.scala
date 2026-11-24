import scala.scalajs.js

class Range(val from: Int, val to: Int) extends js.Object {
  println("primary " + from + ".." + to)
  def this(to: Int) = {
    this(0, to)
    println("from zero")
  }
  def this(label: String) = {
    this(label.length)
    println("labelled " + label)
  }
  def this() = this(1, 2)
  def size: Int = to - from
}

object Jsclassctors {
  def main(args: Array[String]): Unit = {
    println(new Range(2, 5).size)
    println(new Range(4).size)
    println(new Range("abc").size)
    println(new Range().size)
  }
}
