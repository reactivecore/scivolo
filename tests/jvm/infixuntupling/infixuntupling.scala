class Box(val s: String)
extension (b: Box)
  def both(x: Int, y: Int): String = s"two $x $y"
  def pair(x: (Int, Int)): String = s"tuple $x"
  def all(xs: Int*): String = s"all $xs"
extension (b: Box)(using n: Int) def ctx(x: Int, y: Int): String = s"ctx $n $x $y"
@main def infixuntupling(): Unit =
  given Int = 9
  val b = Box("b")
  println(b `both` (1, 2))
  println(b `pair` (1, 2))
  println(b `all` (1, 2))
  println(b `ctx` (1, 2))
