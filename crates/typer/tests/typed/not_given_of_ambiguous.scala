import scala.util.NotGiven

class Label[-T]

object Main:
  def main(args: Array[String]): Unit =
    given a: Label[Int] = Label[Int]()
    given b: Label[Int] = Label[Int]()
    println(summon[NotGiven[Label[Int]]] != null)
