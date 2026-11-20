import scala.annotation.static

class Base

object Base {
  @static private def hidden(x: Int): Int = x * 2
  def viaHidden(x: Int): Int = hidden(x)
}

object Privatestatics {
  def main(args: Array[String]): Unit = println(Base.viaHidden(3))
}
