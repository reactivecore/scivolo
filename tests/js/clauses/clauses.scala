object Clauses {
  def pick(x: Int)[T](y: T): T = { println(x); y }

  def main(args: Array[String]): Unit = {
    val f = (s: String) => pick(1)(s)
    println(pick(2)("b") + f("a"))
  }
}
