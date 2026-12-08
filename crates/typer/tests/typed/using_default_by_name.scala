object Test {
  def m(using y: => Int = 4): Int = y + y
  def n(using y: => Int = 4)(): Int = y
  val a = m
  val b = n()
}
