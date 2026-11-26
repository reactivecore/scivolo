import scala.scalajs.js

trait Sum extends js.Function {
  def apply(xs: Int*): Int
}

trait Joined extends js.Function {
  def apply(sep: String, parts: String*): String
}

trait Tagged extends js.ThisFunction {
  def apply(self: js.Dynamic, parts: String*): String
}

object Jsvarargfunctions {
  def main(args: Array[String]): Unit = {
    val sum: Sum = xs => xs.sum
    println(sum(1, 2, 3))
    println(sum())

    val offset = 10
    val joined: Joined = (sep, parts) => parts.map(_ + offset).mkString(sep)
    println(joined("-", "a", "b"))
    println(js.Dynamic.literal(f = joined).f("+", "x", "y", "z"))

    val tagged: Tagged = (self, parts) => self.tag.toString + parts.mkString(",")
    println(js.Dynamic.literal(tag = "t:", f = tagged).f("p", "q"))
  }
}
