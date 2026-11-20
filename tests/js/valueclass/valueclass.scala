class Meter(val d: Double) extends AnyVal {
  def twice: Meter = Meter(d * 2)
}

object Valueclass {
  def main(args: Array[String]): Unit = {
    println(classOf[Meter])
    println(Meter(1.5).twice.d)
  }
}
