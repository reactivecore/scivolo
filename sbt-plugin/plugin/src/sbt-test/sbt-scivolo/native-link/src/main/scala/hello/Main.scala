package hello

import scala.scalanative.meta.LinktimeInfo

object Greeting {
  def text: String = "Hello, Scivolo!"
}

object Main {
  def main(args: Array[String]): Unit =
    args.headOption match {
      case None         => println(Greeting.text)
      case Some("mode") => println(LinktimeInfo.releaseMode)
      case Some(_)      => println(scala.scalanative.runtime.GC.getMaxHeapSize())
    }
}
