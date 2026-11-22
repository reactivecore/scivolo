import scala.annotation.static

class Staticunused

object Staticunused {
  @static def run(xs: List[Int]): List[Int] = {
    val v = xs.map { x =>
      def unused(y: Int): Int = y * y
      x + 1
    }
    v
  }
}
