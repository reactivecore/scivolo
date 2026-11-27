package subset

object Shout:
  def main(args: Array[String]): Unit =
    println(s"${shout("hi")} ${shout(greeting)} ${Main.name(Dot)}")
