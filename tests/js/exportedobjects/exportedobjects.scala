object Types:
  enum Color:
    case Red, Green
  object Consts:
    val answer = 42
    def greet(name: String) = s"hello $name"

object Api:
  export Types.*

object Use:
  import Api.Color.Green
  import Api.Consts.{answer, greet}
  def color = Green
  def all = (answer, greet("js"))

object Test:
  def main(args: Array[String]): Unit =
    println(Use.color)
    println(Use.all)
