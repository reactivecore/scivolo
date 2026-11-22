object Javastatics:
  def main(args: Array[String]): Unit =
    println(scala.runtime.Statics.mix(1, 2))
    println(scala.runtime.Statics.finalizeHash(7, 1))
