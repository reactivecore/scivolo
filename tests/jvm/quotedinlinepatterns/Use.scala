object Use:
  def main(args: Array[String]): Unit =
    val n = 3
    println(M.m(n + 1))
    println(M.m(Option(5)))
    println(M.m(List("a")))
    println(M.m("b"))
