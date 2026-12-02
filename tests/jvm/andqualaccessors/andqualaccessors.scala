package andqualaccessors

class Box(private val inner: Box | Null, private val v: Int):
  inline def plain(b: Box): Int = b.v
  inline def nested(b: Box): Int = b.inner.nn.v

object Andqualaccessors:
  def main(args: Array[String]): Unit =
    val x = Box(null, 1)
    val y = Box(Box(null, 2), 3)
    println(x.plain(y))
    println(x.nested(y))
