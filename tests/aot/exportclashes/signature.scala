import scala.scalanative.unsafe.*

object signature {
  @exported("scivolo_sig") def f(x: CInt): CInt = x * 2

  @extern object c {
    @name("scivolo_sig") def g(x: CDouble): CDouble = extern
  }

  def main(args: Array[String]): Unit = {
    println(f(1))
    if (args.nonEmpty) println(c.g(21.0))
  }
}
