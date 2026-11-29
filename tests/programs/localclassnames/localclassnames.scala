// The numbers of local and anonymous classes: a package's top-level definitions after its other
// statements, a local case class before its companion's accessor, a class in a lambda before
// the anonymous class of that lambda.
package names {
  trait G { def x: Int }
  abstract class M { def map(s: String): String }

  object Q { val g: G = new G { def x = 2 } }
  def p: G = new G { def x = 3 }
  object R { val g: G = new G { def x = 4 } }
}

import names.*

def f: G = new G { def x = 1 }

object Block {
  var seen = ""
  {
    case class B(i: Int)
    object Helper { val b = B(1) }
    seen = B(2).getClass.getName + " " + Helper.getClass.getName + " " + B.getClass.getName
  }
}

class Holder(n: Int) {
  val nested: M = x => {
    val inner: M = s => s + n
    inner.map(x) + inner.getClass.getName
  }
}

object N { def h: G = new G { def x = 5 } }

@main def localclassnames(): Unit =
  println(List(f, Q.g, p, R.g, N.h).map(_.getClass.getName).mkString(" "))
  println(Block.seen)
  val h = Holder(1)
  println(h.nested.map("a") + " " + h.nested.getClass.getName)
