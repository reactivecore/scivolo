import scala.scalajs.js

class Holder(val base: Int) {
  def make(u: Int): Int = {
    class L(val x: Int) {
      object O {
        def get: Int = x + base + u
        object Deep {
          def d: Int = x * 2
        }
      }
      object `we$$ird$_$name` {
        def w: Int = x + 1
      }
      object `a$` {
        def `b$$$c`: Int = x + 3
      }
    }
    val l = new L(3)
    object Top {
      def t: Int = base + u
      object `$$$` {
        def q: Int = base
      }
    }
    l.O.get + l.O.Deep.d + l.`we$$ird$_$name`.w + l.`a$`.`b$$$c` + Top.t + Top.`$$$`.q
  }
}

object Main {
  def main(args: Array[String]): Unit =
    println(new Holder(5).make(10))
}
