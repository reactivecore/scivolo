import scala.annotation.static

class Base

object Base {
  @static def tag(x: Int): Int = x + 1
  @static private def hidden(x: Int): Int = x * 2
  def viaHidden(x: Int): Int = hidden(x)
}

class Inheritedstatics extends Base

object Inheritedstatics {
  def tag(s: String): String = s + "!"
  def hidden(s: String): String = s + "?"

  def main(args: Array[String]): Unit = println(tag("t") + Base.tag(1) + hidden("h") + Base.viaHidden(3))
}
