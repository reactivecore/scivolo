class AqBox(private val inner: AqBox | Null, private val v: Int):
  inline def plain(b: AqBox): Int = b.v
  inline def nested(b: AqBox): Int = b.inner.nn.v

object Andqualaccessors:
  def main(args: Array[String]): Unit =
    val x = AqBox(null, 1)
    val y = AqBox(AqBox(null, 2), 3)
    println(x.plain(y))
    println(x.nested(y))
