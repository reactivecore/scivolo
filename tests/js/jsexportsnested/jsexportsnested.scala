import scala.scalajs.js
import scala.scalajs.js.annotation.*

object Lib {
  @JSExport
  class Foo(val x: Int) {
    @JSExport def twice: Int = x * 2
  }

  @JSExport("Renamed")
  class Bar(val s: String) {
    @JSExport def this(n: Int) = this("n" + n)
    @JSExport def show: String = s
  }

  @JSExport
  object Baz {
    @JSExport def hi: String = "baz"
  }

  @JSExport
  class Native extends js.Object {
    def v: Int = 7
  }
}

object Main {
  def main(args: Array[String]): Unit = {
    val lib = Lib.asInstanceOf[js.Dynamic]
    println(lib.Foo(3).twice)
    println(lib.Renamed("a").show)
    println(lib.Baz.hi)
    println(js.Dynamic.newInstance(lib.Native)().v)
  }
}
