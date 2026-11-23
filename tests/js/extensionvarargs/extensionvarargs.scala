class Meters(val n: Int) extends AnyVal {
  def plus(ms: Int*): Int = n + ms.sum
}

object Extensionvarargs {
  def main(args: Array[String]): Unit = {
    println("%d-%s".format(3, "x"))
    println(new Meters(1).plus(2, 3))
  }
}
