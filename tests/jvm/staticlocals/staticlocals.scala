import scala.annotation.static

class Staticval

object Staticval {
  println("init Staticval")
  @static def viaVal(xs: List[Int]): List[Int] = {
    val f = (x: Int) => x + 1
    xs.map(f)
  }
  @static val sv: Int => Int = { val g = (x: Int) => x * 3; g }
}

class Staticdirect

object Staticdirect {
  println("init Staticdirect")
  @static def direct(xs: List[Int]): List[Int] = xs.map(x => x * 2)
}

object Staticlocals {
  def main(args: Array[String]): Unit = {
    println("main")
    println(Staticdirect.direct(List(1, 2)))
    println(Staticval.viaVal(List(1, 2)))
    println(Staticval.sv(2))
  }
}
