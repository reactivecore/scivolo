object Javastatics:
  def main(args: Array[String]): Unit =
    val ch = 'x'
    println(String.valueOf(ch))
    println(String.valueOf(42).length)
    println(Integer.toHexString(255))
    println(java.lang.Math.max(3, 7))
