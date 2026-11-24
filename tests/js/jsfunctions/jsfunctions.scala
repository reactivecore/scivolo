import scala.scalajs.js

object Fun {
  def main(args: Array[String]): Unit = {
    val f: js.Function1[Int, Int] = x => x + 1
    println(f(2))
    val g: js.Function1[Int, Int] = (x: Int) => x * 3
    println(js.Array(1, 2).map(g).join(","))
    js.Dynamic.global.setTimeout(() => println("later"), 1)
  }
}
