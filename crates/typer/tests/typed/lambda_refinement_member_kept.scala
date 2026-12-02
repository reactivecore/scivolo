trait TC { type This[X]; def inject[A](x: This[A]): String }
object Test {
  def inj[A, F[_]](x: F[A])(ev: TC { type This = [X] =>> F[X] }): String = ev.inject(x)
  def main(args: Array[String]): Unit =
    println(inj(List(1))(new TC { type This[X] = List[X]; def inject[A](x: List[A]) = x.toString }))
}
