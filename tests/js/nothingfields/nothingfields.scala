class Holder(fail: Boolean):
  @volatile var x: Nothing = if fail then throw new Error("x") else null.asInstanceOf[Nothing]

object Nothingfields:
  def main(args: Array[String]): Unit =
    try println(new Holder(true).x)
    catch case e: Error => println("caught " + e.getMessage)
