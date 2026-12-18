/** Large arrays, each dead before the next one: a heap of two of them holds the program. */
object largearrays {
  def fill(n: Int): Int = {
    val a = new Array[Boolean](n)
    a(n - 1) = true
    if (a(n - 1)) 1 else 0
  }

  def main(args: Array[String]): Unit = {
    var sum = 0
    var i = 0
    while (i < 10) { sum += fill(5000000); i += 1 }
    println(sum)
  }
}
