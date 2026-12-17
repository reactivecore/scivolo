trait T {
  type X
  def f: (X match { case Int => List[Int]; case _ => String }) => Unit
}
class I extends T { type X = Int; def f: List[Int] => Unit = (l: List[Int]) => println(l.head + 1) }

object Test {
  def main(args: Array[String]): Unit = {
    val g = { val y: T = new I; y.f }
    val h: Nothing => Unit = g
    println(h != null)
  }
}
