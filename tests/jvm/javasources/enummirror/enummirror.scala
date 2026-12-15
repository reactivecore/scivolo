import je.Color
import scala.deriving.Mirror

object enummirror:
  def code(c: Color): Int = c match
    case Color.RED => 1
    case Color.GREEN => 2

  def main(args: Array[String]): Unit =
    println(code(Color.GREEN))
    println(compiletime.testing.typeChecks("summon[Mirror.SumOf[Color]]"))
