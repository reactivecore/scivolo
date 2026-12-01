object javalibhelperparents:
  def main(args: Array[String]): Unit =
    val f = new java.util.Formatter()
    f.format("%d-%s", Integer.valueOf(1), "a")
    println(f.out())
    println(f.locale() != null)
    println(f.ioException())
    f.flush()
    f.close()
