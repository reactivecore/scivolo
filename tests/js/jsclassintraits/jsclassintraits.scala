import scala.scalajs.js

trait Holder {
  def base: Int

  class Member(val y: Int) extends js.Object {
    def sum(): Int = base + y
  }

  def make(z: Int): Member = new Member(z)
}

class Impl(val base: Int) extends Holder

object Single extends Holder {
  def base: Int = 100
}

object Main {
  def main(args: Array[String]): Unit = {
    val h = new Impl(10)
    println(new h.Member(5).sum())
    println(h.make(7).sum())
    println(Single.make(1).sum())
    println(new Single.Member(2).asInstanceOf[js.Dynamic].y)
  }
}
