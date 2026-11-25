class In(val a: Int = 1, val b: String = "b")

object liftedconstants {
  def describe(k: Int): String = "x" * k
  def main(args: Array[String]): Unit = {
    val i = new In(
      b = describe(2),
      a = { 1 + 1 }
    )
    println(i.b + i.a)
  }
}
