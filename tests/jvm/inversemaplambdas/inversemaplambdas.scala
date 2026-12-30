/** Lambdas with several parameters for a function of the tuple a match type gives. */
object inversemaplambdas {
  def optional[T <: Tuple: Tuple.IsMappedBy[Option]](t: T)(f: Tuple.InverseMap[T, Option] => Int): Int = f(values(t))
  def any[T <: Tuple](t: T)(f: Tuple.InverseMap[T, Option] => String): String = f(values(t))

  private def values[T <: Tuple](t: T): Tuple.InverseMap[T, Option] =
    Tuple.fromArray(t.toArray.map { case Some(x) => x; case x => x }).asInstanceOf[Tuple.InverseMap[T, Option]]

  def main(args: Array[String]): Unit = {
    println(optional(Option(1), Option(2), Option(3))(_ + _ + _))
    println(optional((Option(1), Option(2), Option(3)))((a, b, c) => a * 100 + b * 10 + c))
    println(any((Option(1), Option("s")))((a, b) => b + a))
    println(any((Option(1), Option("s")))(_.toString + _))
  }
}
