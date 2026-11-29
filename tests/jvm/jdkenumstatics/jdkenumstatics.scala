import java.util.concurrent.TimeUnit

object Jdkenumstatics {
  def main(args: Array[String]): Unit = {
    val m = new java.util.EnumMap[TimeUnit, Int](classOf[TimeUnit])
    m.put(TimeUnit.SECONDS, 1)
    m.put(TimeUnit.DAYS, 7)
    println(m)
    val s = java.lang.Enum.valueOf[TimeUnit](classOf[TimeUnit], "SECONDS")
    println(s)
    println(s.ordinal)
  }
}
