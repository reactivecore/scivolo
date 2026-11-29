import scala.scalajs.js
import scala.scalajs.js.annotation.*

object Names {
  val sym = js.Symbol("bar")
  val other = js.Symbol("other")
}

object D1 extends js.Object {
  @JSName(Names.sym) def foo: Int = 1
  @JSName(Names.other) def plus(n: Int): Int = n + 1
}

class C extends js.Object {
  @JSName(Names.sym) def twice(n: Int): Int = n * 2
}

trait T extends js.Object {
  @JSName(Names.sym) def twice(n: Int): Int
}

object Main {
  def main(args: Array[String]): Unit = {
    println(D1.foo)
    println(D1.plus(2))
    val c = new C
    println(c.twice(3))
    println(c.asInstanceOf[T].twice(4))
    println(c.asInstanceOf[js.Dynamic].selectDynamic("twice") == js.undefined)
  }
}
