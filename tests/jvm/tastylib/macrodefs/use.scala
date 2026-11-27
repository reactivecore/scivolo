import scala.quoted.*

object OneImpl:
  def one(using Quotes): Expr[Int] = Quoting.one

object Use:
  def main(args: Array[String]): Unit =
    println(Mac.shout("hi"))
    println(Mac.bang(" hey "))
