import nested.{Box, Ids, Keyed, Outer, Projections, Registry}
import nested.strings.*

class Wide(b: Int) extends Outer(b) {
  class Deeper(k: Int) extends Inner(k) {
    override def sum: Int = super.sum + 1000
  }
}

object Nested {
  def main(args: Array[String]): Unit = {
    val o = new Outer(10)
    val i = o.inner(5)
    println(i.sum)
    val j = new o.Inner(7)
    println(j.sum + o.total(j))
    println(o.Counter.next)
    println(new o.Ops(4).twice)
    println("hi".shout)
    val w = new Wide(1)
    println(new w.Deeper(2).sum)
    val box = new Box("x")
    box.cell(3) match {
      case box.Cell(b, n) => println(s"$b$n")
    }
    println(new box.Shown {}.show)
    println(Ids.value(Ids("id")))
    println(Projections.kOf(o.inner(3)) + Projections.kOf(new w.Deeper(4)))
    val key: Int = Projections.keyOf(new Keyed { type K = Int; def key: Int = 5 })
    println(key)
    val reg = new Registry { def tag = "r" }
    println(reg.Items.first)
    println(reg.Entry(2))
  }
}
