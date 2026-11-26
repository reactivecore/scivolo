import scala.scalajs.js

trait A {
  def base: Int
  object N extends js.Object {
    def n: Int = base * 3
  }
}

class Impl(val base: Int) extends A

object Main {
  def main(args: Array[String]): Unit = {
    val i = new Impl(10)
    println(i.N.n)
    println(i.N eq i.N)
  }
}
