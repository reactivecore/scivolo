import scala.reflect.Selectable.reflectiveSelectable

object R {
  def r(s: String): String = "rs"
  def r: { def apply(i: Int): String } = new { def apply(i: Int): String = "str" + i }
}
object Q {
  def q: { def apply(i: Int): String } = new { def apply(i: Int): String = "q" + i }
}

@main def overloadstructapply(): Unit = {
  println(R.r(1))
  println(R.r("a"))
  println(Q.q(2))
}
