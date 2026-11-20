import scala.annotation.static

class Staticmethods

object Staticmethods {
  @static def twice(x: Int): Int = x * 2
  def twice(s: String): String = s + s
  def thrice(x: Int): Int = x * 3

  def main(args: Array[String]): Unit = println(twice(4) + thrice(1) + twice("a").length)
}
