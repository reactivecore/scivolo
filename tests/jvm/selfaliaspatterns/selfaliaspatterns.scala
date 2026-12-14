class Box(val n: Int) { self =>
  def same(x: Any): Boolean = x match
    case `self` => true
    case _ => false
  def inside(x: Any): Boolean = x match
    case Some(`self`) => true
    case _ => false
}

object Test:
  def main(args: Array[String]): Unit =
    val b = Box(1)
    println((b.same(b), b.same(Box(2)), b.inside(Some(b)), b.inside(Some("s"))))
