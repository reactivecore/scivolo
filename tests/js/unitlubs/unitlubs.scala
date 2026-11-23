object unitlubs:
  def either(x: java.lang.StringBuilder | scala.runtime.BoxedUnit): String = String.valueOf(x)

  def main(args: Array[String]): Unit =
    val buf = new java.lang.StringBuilder()
    for (i <- 0 until 4) {
      if (i > 1) buf.append(i)
      else {
        for (j <- 0 to i) buf.append('%')
      }
    }
    println(buf)
    println(either(buf))
    println(either(scala.runtime.BoxedUnit.UNIT))
