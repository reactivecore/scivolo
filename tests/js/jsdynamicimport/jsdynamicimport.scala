import scala.scalajs.js

object Lazy {
  def twice(n: Int): Int = n * 2
}

class Holder(val base: Int) {
  def load(extra: Int): js.Promise[Int] = js.dynamicImport {
    Lazy.twice(base + extra)
  }

  def later(extra: Int): js.Promise[Int] = js.dynamicImport {
    val local = extra * 2
    base + local + Lazy.twice(1)
  }
}

object Jsdynamicimport {
  def main(args: Array[String]): Unit = {
    val local = 20
    val p: js.Promise[Int] = js.dynamicImport(Lazy.twice(local + 1))
    p.`then`[Unit] { (n: Int) =>
      println(n)
      new Holder(1).load(2).`then`[Unit] { (m: Int) =>
        println(m)
        val unit: js.Promise[String] = js.dynamicImport("done")
        unit.`then`[Unit] { (s: String) =>
          println(s)
          new Holder(100).later(5).`then`[Unit] { (v: Int) =>
            println(v)
            js.dynamicImport(s.length).`then`[Unit]((n: Int) => println(n))
          }
        }
      }
    }
  }
}
