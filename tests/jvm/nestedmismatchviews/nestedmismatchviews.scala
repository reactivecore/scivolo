class Box(val n: Int):
  def flip(x: Option[Int]): String = s"member $x"
  def flop(x: Option[Int], y: Int): String = s"member $x $y"

extension (b: Box)
  def flip(x: Option[String]): String = s"extension $x"
  def flop(x: Option[String], y: String): String = s"extension $x $y"

@main def nestedmismatchviews(): Unit =
  println(Box(1).flip(Some("a")))
  println(Box(1).flop(Some("a"), "b"))
