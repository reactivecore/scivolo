class Inner[A, B](val first: A, val second: B)

object bindtwice {
  def loop[T](next: Any): Any = next match {
    case i: Inner[T @unchecked, T @unchecked] => i
    case _ => next
  }

  def main(args: Array[String]): Unit = println(loop[Int](Inner[Int, Int](1, 2)) != null)
}
