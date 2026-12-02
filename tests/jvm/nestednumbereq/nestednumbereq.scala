object O:
  class N(val v: Int) extends Number:
    def intValue = v
    def longValue = v.toLong
    def floatValue = v.toFloat
    def doubleValue = v.toDouble
    override def equals(o: Any) = true
    override def hashCode = v

object Nestednumbereq:
  def main(args: Array[String]): Unit =
    val big: Any = BigInt(1)
    val n = new O.N(1)
    println(n == big)
