import scala.scalajs.js

trait A {
  def base: Int
  object N extends js.Object {
    def n: Int = base * 3
  }
}

trait B extends A

class Impl(val base: Int) extends B

object Two extends A {
  def base: Int = 2
}

object Main {
  def main(args: Array[String]): Unit = {
    val i = new Impl(10)
    println(i.N.n)
    println(i.N eq i.N)
    println(i.N == i.N)
    println(Two.N.n)
  }
}
