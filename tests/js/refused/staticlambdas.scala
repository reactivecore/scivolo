// refused: a member of an enclosing instance on the JVM
import scala.annotation.static

class Staticlambdas

object Staticlambdas {
  println("init")
  @static def twice(xs: List[Int]): List[Int] = xs.map(x => x * 2)

  def main(args: Array[String]): Unit = println(twice(List(1, 2)))
}
