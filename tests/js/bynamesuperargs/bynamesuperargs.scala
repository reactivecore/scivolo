abstract class Counted(label: => String, start: Int, step: Int):
  def show: String = label + ":" + start + "+" + step

object Named extends Counted(step = { println("step"); 2 }, start = { println("start"); 1 }, label = "named")

object Bynamesuperargs:
  def main(args: Array[String]): Unit =
    println(Named.show)
