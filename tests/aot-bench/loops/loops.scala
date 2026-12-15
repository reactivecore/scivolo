object loops {
  def sieve(n: Int): Int = {
    val composite = new Array[Boolean](n + 1)
    var count = 0
    var i = 2
    while (i <= n) {
      if (!composite(i)) {
        count += 1
        var j = i + i
        while (j <= n) { composite(j) = true; j += i }
      }
      i += 1
    }
    count
  }

  def mix(n: Int): Long = {
    var h = 1L
    var i = 0
    while (i < n) { h = (h ^ i) * 1099511628211L; i += 1 }
    h
  }

  def main(args: Array[String]): Unit = {
    var total = 0L
    var i = 0
    while (i < 10) { total += sieve(5000000) + mix(20000000); i += 1 }
    println(total)
  }
}
