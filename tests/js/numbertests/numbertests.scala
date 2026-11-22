class Nums:
  def num(a: Int | Double): Int = a match
    case _: (Float | Boolean) => 1
    case _ => 0
object Numbertests:
  def main(args: Array[String]): Unit =
    val n = Nums()
    println(n.num(4))
    println(n.num(4.5))
    println(n.num(0.1))
