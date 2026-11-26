// refused: 6:43: Illegal use of js.await().
import scala.scalajs.js

object Main {
  def main(args: Array[String]): Unit = {
    val p = js.async { List(1, 2).map(i => js.await(js.Promise.resolve[Int](i))) }
    println(p)
  }
}
