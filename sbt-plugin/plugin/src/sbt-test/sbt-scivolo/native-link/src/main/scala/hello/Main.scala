package hello

object Greeting {
  def text: String = "Hello, Scivolo!"
}

object Main {
  def main(args: Array[String]): Unit =
    if (args.isEmpty) println(Greeting.text)
    else println(scala.scalanative.runtime.GC.getMaxHeapSize())
}
