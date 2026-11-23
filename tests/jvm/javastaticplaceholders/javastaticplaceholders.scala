object javastaticplaceholders {
  trait Shown[U] { def show(u: U): String }
  given Shown[Int] with { def show(u: Int): String = s"int $u" }

  def fold1[T, U: Shown](x: T, op: T => U): String = summon[Shown[U]].show(op(x))

  def main(args: Array[String]): Unit = {
    println(fold1(1, Integer.numberOfLeadingZeros(_)))
    println(fold1(255, Integer.bitCount(_)))
  }
}
