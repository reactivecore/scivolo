import scala.scalajs.js
import scala.scalajs.js.|

object PseudoUnionImport {
  def describe(x: Int | String): String = x match {
    case i: Int    => s"int $i"
    case s: String => s"string $s"
  }

  def main(args: Array[String]): Unit = {
    val x: Int | js.Thenable[Int] = 42
    println(x)
    val f: js.Function1[Int | js.Thenable[Int], ?] = (y: Int | js.Thenable[Int]) => println(y)
    f(7)
    println(describe(1))
    println(describe("a"))
    val p = |.from[Int, Int, String](3)
    println(p)
  }
}
