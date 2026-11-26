package p

import scala.scalajs.js

trait A {
  def base: Int
  class M(val y: Int) extends js.Object {
    def sum(): Int = base + y
  }
}

trait B extends A {
  class K extends M(1) {
    def k: Int = sum() * 2
  }
  val first: Int = 7
}

trait C {
  class Q(val q: Int = 9) extends js.Object
}

class Impl(val base: Int) extends B with C

object Holder {
  trait Inside {
    class I(val i: Int) extends js.Object
  }
  object One extends Inside
}

object Main {
  def main(args: Array[String]): Unit = {
    val h = new Impl(10)
    println(new h.M(5).sum())
    println(new h.K().k)
    println(new h.Q().q)
    println(h.first)
    println(new Holder.One.I(4).i)
    val ms: js.Dynamic = js.constructorOf[h.M]
    println(js.Dynamic.newInstance(ms)(2).asInstanceOf[h.M].sum())
  }
}
