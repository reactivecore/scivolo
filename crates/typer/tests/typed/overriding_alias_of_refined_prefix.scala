object Test {
  abstract class I { type X; def chk(x: X): Unit = () }
  abstract class J extends I { type Y; type X = List[Y]; def jx: List[Y] = Nil }
  val j: J { type Y = Int } = null
  def run = j.chk(j.jx)
}
