abstract class Inc { def apply(x: Int): Int }
abstract class Maker { def make(x: Int): Inc }

class Holder(n: Int) {
  def adder(k: Int): Maker = x => {
    val g: Inc = y => y + k + x
    g
  }
  val nested: Maker = x => {
    val g: Inc = y => y + n + x
    g
  }
}

object lambdaenclosingmethods {
  def main(args: Array[String]): Unit = {
    val h = Holder(1)
    for inc <- List(h.adder(2).make(3), h.nested.make(3)) do
      val c = inc.getClass
      println(s"${inc(4)} ${Option(c.getEnclosingMethod).map(_.getName)} ${c.getEnclosingClass.getSimpleName}")
  }
}
