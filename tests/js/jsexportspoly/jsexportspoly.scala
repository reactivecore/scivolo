import scala.scalajs.js
import scala.scalajs.js.annotation.*

class Poly {
  @JSExport
  def first[T](xs: js.Array[T]): T = xs(0)
  @JSExport
  def pair[A, B <: AnyRef](a: A, b: B): String = s"$a/$b"
}

object Top {
  @JSExportTopLevel("ident")
  def ident[T](x: T): T = x
}

object Main {
  def main(args: Array[String]): Unit = {
    val p = (new Poly).asInstanceOf[js.Dynamic]
    println(p.first(js.Array(5, 6)))
    println(p.pair(1, "x"))
  }
}
