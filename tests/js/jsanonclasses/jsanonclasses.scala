import scala.scalajs.js

trait Opts extends js.Object {
  val name: String
  val size: Int
}

class Base(val tag: String) extends js.Object {
  def describe(): String = "base " + tag
}

class Maker(val prefix: String) {
  val made = new js.Object {
    val label = prefix + "!"
  }
  def make(n: Int): Base = new Base("t" + n) {
    private val secret = n * 2
    var count = 0
    override def describe(): String = prefix + super.describe() + " " + secret
    def bump(): Int = { count += 1; count }
  }
}

object Main {
  def main(args: Array[String]): Unit = {
    val k = 4
    val o = new js.Object {
      val x = 1
      def plus(y: Int): Int = x + y + k
    }
    println(o.asInstanceOf[js.Dynamic].plus(2))
    val opts = new Opts {
      val name = "n"
      val size = k
    }
    println(opts.name + opts.size)
    val m = new Maker("p")
    println(m.made.asInstanceOf[js.Dynamic].label)
    val b = m.make(3)
    println(b.describe())
    val d = b.asInstanceOf[js.Dynamic]
    println(d.bump())
    println(d.bump())
    println(d.count)
    println(js.Object.keys(o).length)
  }
}
