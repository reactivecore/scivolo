package ig

case class U5(n: Int, s: String):
  def x: Int = T.a()

enum U6:
  case P
  case Q(i: Int)
  def x: Int = T.a()

case class U7(n: Int) extends AnyVal:
  def x: Int = T.a()
