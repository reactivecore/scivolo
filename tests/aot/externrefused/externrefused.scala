import scala.scalanative.unsafe.*

object externrefused {
  def main(args: Array[String]): Unit = {
    println("start")
    try println(L.labs(args.length - 5))
    catch { case _: UnsatisfiedLinkError => println("refused") }
  }
}

@extern object L {
  def labs(x: CLong): CLong = extern
  def labs(x: Int): CLong = labs(java.lang.Integer.toUnsignedLong(x).toSize)
}
