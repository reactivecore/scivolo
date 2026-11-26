import scala.scalajs.js

object Lazy {
  def value: Int = 42
}

class Holder(val base: Int) {
  def later(extra: Int): js.Promise[Int] = js.dynamicImport {
    val local = extra * 2
    base + local + Lazy.value
  }
}

object Jsdynamicimport {
  def main(args: Array[String]): Unit = {
    val p = js.dynamicImport { Lazy.value }
    p.`then`[Unit]((v: Int) => println(v))
    val s = "captured"
    js.dynamicImport(s.length).`then`[Unit]((n: Int) => println(n))
    new Holder(100).later(5).`then`[Unit]((v: Int) => println(v))
  }
}
