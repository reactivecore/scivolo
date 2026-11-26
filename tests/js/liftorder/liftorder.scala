class Holder(val base: Int) {
  def make(u: Int): Any = { object L { def x = u }; L.x }
  val init: Any = { object V { def x = 4 }; V.x }
}
@main def run(): Unit = println(Holder(1).init)
