import transparentmacros.*

case class Pair(name: String, n: Int)

@main def transparentmacrosMain(): Unit = {
  println(Outer.next(1))
  println(Outer.spliced(2))
  val pair: Pair => (String, Int) = Outer.toTuple[Pair]
  println(pair(Pair("a", 1)))
  val unit: None.type => EmptyTuple = Outer.toTuple[None.type]
  println(unit(None))
}
