trait RefinedImportHelper[A] {
  type Q
  def pretty(a: A): String = s"<$a>"
  implicit def ord: Ordering[A]
}

object refinedimplicitimports {
  def run(): String = {
    val helper = new RefinedImportHelper[Int] {
      type Q = String
      implicit def ord: Ordering[Int] = Ordering.Int.reverse
      def extra: Int = 1
    }
    import helper.{ pretty, ord }
    pretty(List(3, 1, 2).sorted.head)
  }

  def main(args: Array[String]): Unit = println(run())
}
