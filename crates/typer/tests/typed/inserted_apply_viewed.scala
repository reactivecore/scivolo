import scala.language.implicitConversions

object Test {
  case class Curried[T, T2](f: (T, T2) => String) {
    def apply(t: T) = (s: T2) => f(t, s)
  }
  implicit def curried[T](f: (T, String) => String): Curried[T, String] = Curried(f)

  def main(args: Array[String]): Unit = {
    val fn = (a: Int, s: String) => s + a
    val g: String => String = fn(1)
    println(g("x") + fn(2, "y"))
  }
}
