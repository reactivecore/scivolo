package lib {
  class ann extends scala.annotation.StaticAnnotation
}

import lib.*

object ann {
  @ann def f: Int = 1
}

object Main {
  def main(args: Array[String]): Unit = println(ann.f)
}
