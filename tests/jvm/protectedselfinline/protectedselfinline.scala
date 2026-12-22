class Fact { protected def factory: String = "f"; protected var v: Int = 1 }
trait Snip { outer: Fact =>
  inline def direct(n: Int): String = outer.factory + n
  inline def bump(): Int = { outer.v = outer.v + 1; outer.v }
}
class Both extends Fact with Snip

object Test {
  def main(args: Array[String]): Unit = {
    val b = new Both
    println(b.direct(1))
    println(b.bump())
  }
}
