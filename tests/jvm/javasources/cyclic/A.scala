package cyclic

import cyclicj.{Builder, Inherits, Sub}
import cyclicj.Sub.Nested

object First {
  val inherited = new Nested().foo
  val node = new Sub.Nested().node.next

  def take(t: Z.T): String = "T"
  def take(s: String): String = "S"
  val overloaded = take(new Nested())

  given Ordering[Z.T] = Ordering.by(_.foo)
  val sorted = List[Z.T](new Nested()).sorted.size
}

@main def Cyclic(): Unit = {
  println(new Builder().build().n)
  println((First.inherited, First.node, First.overloaded, First.sorted))
  println((Z.made.twice, Z.made.mark, (Z.made: Z.Base).n))
  println(Sub.first(new Z.Known(8)).id)
  println(new Sub.Holder[Z.Known](new Z.Known(9)).item().t.id)
  println(Z.self.foo)
  val j = new Inherits()
  println((j.make().n, j.named().n, j.extra().k))
}
