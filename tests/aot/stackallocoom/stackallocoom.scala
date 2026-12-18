import scala.scalanative.unsafe.*

/** `stackalloc` memory that the exhausted heap cannot hold: the program stops. */
object stackallocoom {
  def deep(k: Int, size: Int): Int = {
    val p = stackalloc[Byte](size)
    p(0) = 1.toByte
    if (k == 0) p(0).toInt else deep(k - 1, size) + p(0).toInt
  }

  def main(args: Array[String]): Unit = {
    var keep: List[String] = Nil
    var n = 0
    try {
      while (true) keep = ("x" * 8) :: keep
    } catch {
      case e: OutOfMemoryError => n = deep(4000, 4000)
    }
    keep = Nil
    println(s"after $n")
  }
}
