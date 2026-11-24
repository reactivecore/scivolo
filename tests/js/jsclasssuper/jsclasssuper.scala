import scala.scalajs.js

abstract class Shape(val name: String) extends js.Object {
  def area: Double
  def describe(): String = name + " of area " + area
  var tag: String = "plain"
  private def secret(): Int = 7
  protected def hidden(): Int = secret() + 1
  def label: String = "L"
}

class Square(side: Double) extends Shape("square") {
  def area: Double = side * side
  override def describe(): String = "[" + super.describe() + "]"
  override def toString(): String = "Square(" + side + ")"
  def peek(): Int = hidden()
  def retag(t: String): Unit = {
    tag = t + "!"
  }
  override def label: String = super.label + "2"
}

object Jsclasssuper {
  def main(args: Array[String]): Unit = {
    val s = new Square(3)
    println(s.area)
    println(s.describe())
    println(s.toString())
    println(s.peek())
    s.retag("x")
    println(s.tag)
    println(s.label)
    val sh: Shape = s
    println(sh.describe())
    println(sh.name)
    println(s.isInstanceOf[Shape])
    println((s: Any).isInstanceOf[Square])
  }
}
