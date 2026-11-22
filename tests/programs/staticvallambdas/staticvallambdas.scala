import scala.annotation.static

class Wnames

object Wnames {
  private def secret(x: Int): Int = x + 10
  @static def direct(xs: List[Int]): List[Int] = xs.map(x => x * 2)
  @static def viaVal(xs: List[Int]): List[Int] = {
    val f = (x: Int) => x + 1
    xs.map(f)
  }
  @static def nested(xs: List[Int]): List[Int] = {
    val v = xs.map(x => List(x).map(y => y + x).head)
    v
  }
  @static def priv(xs: List[Int]): List[Int] = {
    val g = (x: Int) => secret(x)
    xs.map(g)
  }
}

object Staticvallambdas {
  def main(args: Array[String]): Unit = {
    println(Wnames.direct(List(1, 2)))
    println(Wnames.viaVal(List(1, 2)))
    println(Wnames.nested(List(1, 2)))
    println(Wnames.priv(List(1, 2)))
  }
}
