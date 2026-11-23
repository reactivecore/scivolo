class Days extends Enumeration {
  val Mon, Tue, Wed = Value
}

object Innerobjects {
  def main(args: Array[String]): Unit = {
    val days = new Days
    println(days.ValueSet(days.Wed, days.Mon))
    println(days.ValueSet.empty + days.Tue)
  }
}
