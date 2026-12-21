package b {
  object Uses:
    def run(): Unit =
      val j = new J
      println(j.fresh().who)
      println(j.in())
      println(j.out())
}

object Test:
  def main(args: Array[String]): Unit = b.Uses.run()
