class Holder(val base: Int) {
  def make(u: Int): Any = { object L { def x = u }; L.x }
  val init: Any = { object V { def x = 4 }; V.x }
}

object Liftorder {
  def main(args: Array[String]): Unit = println(Holder(1).init)
}
