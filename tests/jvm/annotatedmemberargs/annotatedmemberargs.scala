class Inner[A, B](val nested: List[B], val first: A)

object annotatedmemberargs {
  def loop[T](next: Any): Any = next match {
    case i: Inner[T @unchecked, T @unchecked] =>
      val nested = i.nested
      val first = i.first
      (first, nested)
    case _ => next
  }

  def main(args: Array[String]): Unit = {
    println(loop[Int](Inner[Int, Int](List(1), 2)))
    println(loop[Int]("x"))
  }
}
