import scala.scalajs.js

class Base(val tag: String) extends js.Object {
  def describe(): String = "base " + tag
}

class Holder(val base: Int) {
  var created = 0

  class Member(val y: Int) extends js.Object {
    created += 1
    def sum(): Int = base + y
    def this() = this(100)
  }

  class Tagged(t: String, val n: Int = 3) extends Base(t) {
    override def describe(): String = super.describe() + " in " + base + " x" + n
  }

  def make(z: Int): Member = new Member(z)
}

object Main {
  def main(args: Array[String]): Unit = {
    val h = new Holder(10)
    val m = new h.Member(5)
    println(m.sum())
    println(h.make(7).sum())
    println(new h.Member().sum())
    println(h.created)
    println(new h.Tagged("t").describe())
    println(new h.Tagged("u", 4).describe())
    val other = new Holder(1)
    println(new other.Member(1).sum())
    println(m.asInstanceOf[js.Dynamic].y)
  }
}
