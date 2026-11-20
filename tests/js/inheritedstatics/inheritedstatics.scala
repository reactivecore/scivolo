import scala.annotation.static

class Base

object Base {
  @static def tag(x: Int): Int = x + 1
}

class Inheritedstatics extends Base

object Inheritedstatics {
  def tag(s: String): String = s + "!"

  def main(args: Array[String]): Unit = println(tag("t") + Base.tag(1))
}
