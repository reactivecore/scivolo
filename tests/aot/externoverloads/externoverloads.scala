import scala.scalanative.unsafe.*
import scala.scalanative.libc.stdlib

object externoverloads {
  def main(args: Array[String]): Unit = {
    val n = args.length - 5
    println(L.labs(n))
    println(L.labs(-7))
    val p = stdlib.calloc(n + 13, 1)
    println(p == null)
    stdlib.free(p)
  }
}

@extern object L {
  def labs(x: CLong): CLong = extern
  def labs(x: Int): CLong = labs(x.toSize)
}
