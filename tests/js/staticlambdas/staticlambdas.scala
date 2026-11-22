import scala.annotation.static

class Staticlambdas

object Staticlambdas {
  println("init")
  @static def twice(xs: List[Int]): List[Int] = xs.map(x => x * 2)
  @static def shout(xs: List[String]): List[String] = xs.map(s => s + "!")

  def main(args: Array[String]): Unit = println(twice(List(1, 2)) ++ shout(List("a")))
}
