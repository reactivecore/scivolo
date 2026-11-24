import scala.scalajs.js

class Joiner extends js.Object {
  def join(sep: String, parts: String*): String = parts.mkString(sep)
  def join(n: Int): String = "n" * n
  def pad(s: String, width: Int = 4): String = s + "." * (width - s.length)
  def pad(n: Int): String = "#" + n
}

class Point(val x: Int, val y: Int) extends js.Object {
  def this(x: Int) = this(x, 0)
  def this(label: String, scale: Int = 10) = this(label.length * scale, label.length)
}

object Jsclassoverloadargs {
  def main(args: Array[String]): Unit = {
    val j = new Joiner
    println(j.join("-", "a", "b", "c"))
    println(j.join("-"))
    println(j.join(3))
    println(j.pad("ab"))
    println(j.pad("ab", 6))
    println(j.pad(5))
    val p1 = new Point(1, 2)
    val p2 = new Point(7)
    val p3 = new Point("abc")
    val p4 = new Point("ab", 2)
    println(s"${p1.x},${p1.y} ${p2.x},${p2.y} ${p3.x},${p3.y} ${p4.x},${p4.y}")
  }
}
