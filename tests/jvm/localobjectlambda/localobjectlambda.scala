class Ctx(val n: Int)

abstract class TypeMap(implicit protected var mapCtx: Ctx):
  def apply(x: Int): Int

def use(x: Int)(using c: Ctx): Int = x + c.n

object Test:
  def run(using Ctx): Int =
    object toCapturing extends TypeMap:
      def apply(x: Int): Int =
        val f: Int => Int = y => use(y)
        f(x)
    toCapturing(1)

  def main(args: Array[String]): Unit =
    println(run(using Ctx(41)))
