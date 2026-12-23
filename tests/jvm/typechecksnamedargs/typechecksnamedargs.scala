import scala.compiletime.testing.typeChecks

class Lone {
  def m(x: Int): String = "m " + x
  def n(x: Int, y: Int): Int = x + y
}
object typechecksnamedargs {
  def main(args: Array[String]): Unit = {
    val l = new Lone
    println(typeChecks("l.m(q = 3)"))
    println(typeChecks("l.m(x = 3)"))
    println(typeChecks("l.n(1, x = 2)"))
    println(typeChecks("l.n(1, y = 2)"))
  }
}
