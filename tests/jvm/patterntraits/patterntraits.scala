class Dispatcher extends lib.Dispatching

object patterntraits:
  def main(args: Array[String]): Unit =
    val t = new Dispatcher
    println(t.name)
    t.close()
    println(lib.Sums.sum((1, 2)))
