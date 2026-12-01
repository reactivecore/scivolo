class CslBase {
  def t(x: Int)(y: Int): Int = x + y
}

class CslSub extends CslBase {
  override def t(x: Int)(y: Int): Int =
    super.t(
      x + 1
    )(y)
}

object curriedsuperlines {
  def main(args: Array[String]): Unit = println(new CslSub().t(1)(2))
}
