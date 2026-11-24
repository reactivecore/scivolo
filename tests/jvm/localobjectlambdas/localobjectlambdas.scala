object S:
  def f(in: String): Unit =
    val colors = Array("c")
    def hp(x: Int, c: String): Unit = println(in + x + colors(0) + c)
    object T:
      def ha(xs: List[Int]): Unit =
        for x <- xs do hp(x, "t")
    T.ha(List(1, 2))

object Test:
  def main(args: Array[String]): Unit = S.f("a")
