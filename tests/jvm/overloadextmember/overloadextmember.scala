object O {
  trait X { def by: String = "X" }
  trait Y
  extension (y: Y) def cy: String = "Ycy"
  def p(x: Int | String): X = new X {}
  def p(x: Int | Boolean): Y = new Y {}
  def r: String = p(1).cy
}
object P {
  trait X
  trait Y
  extension (x: X) def cy: String = "Xcy"
  def p(x: Int | String): X = new X {}
  def p(x: Int | Boolean): Y = new Y {}
  def r: String = p(1).cy
}

@main def overloadextmember(): Unit = {
  println(O.r)
  println(P.r)
}
