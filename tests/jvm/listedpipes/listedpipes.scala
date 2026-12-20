import scala.compiletime.testing.typeCheckErrors

type Pure[A] <: Nothing
class IO[+A]
class Stream[+F[_], +O] {
  def through[F2[x] >: F[x], O2](f: Stream[F, O] => Stream[F2, O2]): Stream[F2, O2] = f(this)
}
object Stream {
  def eval[F[_], O](fo: F[O]): Stream[F, O] = new Stream
}

@main def test(): Unit = {
  val p: Stream[Pure, Int] => Stream[Pure, List[Int]] = in => new Stream
  println(typeCheckErrors("Stream.eval(new IO[Int]).through(p)").nonEmpty)
  println(typeCheckErrors("Stream.eval(new IO[Int]).through(p)").map(_.message))
}
