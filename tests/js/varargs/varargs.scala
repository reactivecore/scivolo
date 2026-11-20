object Varargs {
  def ints(xs: Int*): String = xs.mkString(",")
  def longs(xs: Long*): String = xs.mkString(",")
  def floats(xs: Float*): String = xs.mkString(",")
  def doubles(xs: Double*): String = xs.mkString(",")
  def chars(xs: Char*): String = xs.mkString(",")
  def bytes(xs: Byte*): String = xs.mkString(",")
  def shorts(xs: Short*): String = xs.mkString(",")
  def booleans(xs: Boolean*): String = xs.mkString(",")
  def units(xs: Unit*): Int = xs.length
  def strings(xs: String*): String = xs.mkString(",")
  def generic[T](xs: T*): Int = xs.length

  def main(args: Array[String]): Unit = {
    println(ints(1, 2, 3))
    println(longs(4L, 5L))
    println(floats(1.5f))
    println(doubles(2.5, 3.5))
    println(chars('a', 'b'))
    println(bytes(1.toByte, 2.toByte))
    println(shorts(3.toShort))
    println(booleans(true, false))
    println(units((), ()))
    println(strings("x", "y"))
    println(generic(1, "two", 3.0))
  }
}
