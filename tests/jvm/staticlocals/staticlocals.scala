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

class Staticdef

object Staticdef {
  println("init Staticdef")
  @static def viaDef(n: Int): Int = {
    def twice(m: Int): Int = m * 2
    def nested(m: Int): List[Int] = List(m).map(k => twice(k) + n)
    twice(n) + nested(n).head
  }
}

class Staticvaldef

object Staticvaldef {
  println("init Staticvaldef")
  @static def viaValDef(n: Int): Int = {
    def outer(k: Int): Int = k + 100
    val f = (x: Int) => outer(x)
    val v = {
      def inc(m: Int): Int = m + n
      def both(m: Int): Int = inc(m) + outer(m)
      List(1, 2).map(x => both(x)).sum
    }
    f(1) + v
  }
}

object Staticlocals {
  def main(args: Array[String]): Unit = {
    println("main")
    println(Staticdirect.direct(List(1, 2)))
    println(Staticdef.viaDef(3))
    println(Staticvaldef.viaValDef(4))
    println(Staticval.viaVal(List(1, 2)))
    println(Staticval.sv(2))
  }
}
