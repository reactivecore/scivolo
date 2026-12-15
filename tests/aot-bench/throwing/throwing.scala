// Throws an exception without a stack trace through five frames, in a loop.
final class Stop(val n: Int) extends RuntimeException(null, null, false, false)

object throwing {
  def deep(d: Int, e: Stop): Int = if (d == 0) throw e else deep(d - 1, e) + 1

  def main(args: Array[String]): Unit = {
    val e = new Stop(1)
    var sum = 0L
    var i = 0
    while (i < 100000000) {
      try sum += deep(4, e)
      catch { case s: Stop => sum += s.n }
      i += 1
    }
    println(sum)
  }
}
