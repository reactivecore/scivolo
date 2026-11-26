class Pairs(n: Int):
  def map[B](f: (Int, String) => B): List[B] = List(f(n, "p"), f(n + 1, "q"))

object Pairs:
  extension (p: Pairs) def map(f: Int => Int): Int = f(0)

@main def caselambdashapes =
  val zipped = List(0, 1).lazyZip(List("a", "b")).map {
    case (0, s) => s
    case (x, s) => s + x
  }
  println(zipped)
  println(Pairs(1).map { case (1, s) => s; case (x, s) => s * x })
