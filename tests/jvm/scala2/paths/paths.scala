import _root_.paths.*

object PathTypes {
  def main(args: Array[String]): Unit = {
    val c: cases.Case[Int] = Lib.intCase(3)
    println(c.value + Lib.viaAlias(c) + Lib.viaAlias(new Cases.Case(4)))
    println(Lib.viaPackage(cases.Case("p")))

    val i: Int = Fixed.int + 1
    println(i)
    println(Fixed.take(Fixed.make))
    println(Fixed.cell.show(Fixed.make))

    val pair = new Pair(Cell("l"), Cell(2))
    println(pair.showFirst(pair.first))
    println(pair.right.show(pair.second))
    println(Lib.two(pair)(pair.first))

    val hub = new Hub
    println(hub.node.count + hub.node.counts(0) + hub.node.add(_ + 1))
  }
}
