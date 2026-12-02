import maptolib.*

case class Req(a: Int)

object Use:
  def main(args: Array[String]): Unit =
    val in = query[Int]("a").mapTo[Req]
    println(in.show)
