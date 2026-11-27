object Ops:
  extension [A](a: A)
    def :*:[T <: Tuple](t: T): A *: T = a *: t
    def +:[B](b: B)(using sep: String): String = s"$b$sep$a"

object Test:
  def main(args: Array[String]): Unit =
    import Ops.*
    given String = "-"
    println(1 :*: ("a", true))
    println("x" +: 2)
