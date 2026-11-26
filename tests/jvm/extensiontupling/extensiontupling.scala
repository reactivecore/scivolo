class Box:
  def flip(x: Int): String = s"member $x"
  def flip(x: Boolean): String = s"member $x"

extension (b: Box)
  def flip(d: Any): String = s"extension $d"
  def flip(s: String, t: String): String = s"extension $s$t"

@main def extensiontupling(): Unit =
  val b = Box()
  println(b.flip("a", "b"))
  println(flip(b)("a", "b"))
