import implicitmacros.*

object MissingView {
  def main(args: Array[String]): Unit = {
    import implicitmacros.Views.toMeters
    val m: Meters = 3
    println(m.n)
  }
}
