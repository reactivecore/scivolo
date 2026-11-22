object Boxes {
  @annotation.nowarn("cat=deprecation")
  def ints(i: Int): java.lang.Integer = new java.lang.Integer(i)

  @annotation.nowarn("cat=deprecation")
  def longs(s: String): java.lang.Long = new java.lang.Long(s)

  @annotation.nowarn("cat=deprecation")
  def doubles(d: Double): java.lang.Double = new java.lang.Double(d)

  def strings(cs: Array[Char]): String = new String(cs)
  def copies(s: String): String = new String(s)
  def empty(): String = new String()

  def main(args: Array[String]): Unit = {
    println(ints(41).intValue + 1)
    println(longs("12345678901").longValue)
    println(doubles(1.5).doubleValue * 2)
    println(strings(Array('h', 'i')))
    println(copies("same") == "same")
    println(empty().length)
  }
}
