object negzeroarrays:
  def doubles(): Array[Double] = Array(-0.0, 1.0)
  def floats(): Array[Float] = Array(0.0f, -0.0f)
  def onlyNegZero(): Array[Double] = Array(-0.0, 0.0)
  def longPlusFloat(l: Long, f: Float): Float = l + f
  def floatPlusLong(f: Float, l: Long): Float = f + l

  def main(args: Array[String]): Unit =
    println(1.0 / doubles()(0))
    println(1.0f / floats()(1))
    println(1.0 / onlyNegZero()(0))
    println(longPlusFloat(16777217L, 1.0f))
    println(floatPlusLong(1.0f, 16777217L))
