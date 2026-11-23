object caseclassplaceholders {
  abstract class Highlight(code: String) { def show(text: String): String = s"$code$text" }
  case class Green(text: String) extends Highlight("g:")
  case class Red(text: String) extends Highlight("r:")

  def main(args: Array[String]): Unit = {
    val colors = Seq(Green(_), Red(_))
    println(colors.map(c => c("x")))
    println(colors.map(c => c("y").show("z")))
  }
}
