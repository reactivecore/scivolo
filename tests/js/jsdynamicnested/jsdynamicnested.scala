import scala.scalajs.js

class Box(val n: Int) {
  def inc(k: Int): Int = n + k
  val field: js.Promise[Int] = js.dynamicImport {
    val local = inc(1)
    local * 3
  }
  def nested(): js.Promise[js.Promise[String]] = js.dynamicImport {
    val outer = n.toString
    js.dynamicImport(outer + "!")
  }
}

object Jsdynamicnested {
  def run(xs: List[Int]): List[js.Promise[Int]] = xs.map(x => js.dynamicImport(x + 1))

  def after(p: js.Promise[?])(next: () => Unit): Unit =
    p.`then`[Unit]((v: Any) => { println(v); next() })

  def main(args: Array[String]): Unit = {
    val b = new Box(4)
    def helper(s: String): String = s * 2
    after(b.field) { () =>
      after(b.nested()) { () =>
        after(run(List(1, 2)).head) { () =>
          after(js.dynamicImport(helper("ab"))) { () => println("end") }
        }
      }
    }
  }
}
