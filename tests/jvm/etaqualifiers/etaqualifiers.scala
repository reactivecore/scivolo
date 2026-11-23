class Box(val n: Int):
  def has(s: String): Boolean = s.length == n

class BoxOps(b: Box):
  def has(i: Int): Boolean = i == b.n

given Conversion[Box, BoxOps] = BoxOps(_)

@main def etaqualifiers(): Unit =
  val s = "  ab \n"
  println(s.reverse.dropWhile("\n ".contains).reverse + "|")
  println(List(1, 2, 3).filter(Box(2).has))
  println(List("a", "bb").filter(Box(2).has))
