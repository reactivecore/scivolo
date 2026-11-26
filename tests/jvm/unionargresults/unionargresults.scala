object Unionargresults {
  class Inv[A](val a: A)
  def inv(x: Inv[?]) = x.a
  def main(args: Array[String]): Unit = {
    val hs = inv(if (args.isEmpty) Inv(9) else Inv(10))
    println(List(hs))
  }
}
