final class EitherIdOps[A](val obj: A) extends AnyVal {
  def asLeft[B]: Either[A, B] = Left(obj)
  def asRight[B]: Either[B, A] = Right(obj)
}
trait FlatMap[F[_]] { def name: String }
object FlatMap {
  implicit def forEither[A]: FlatMap[({ type L[X] = Either[A, X] })#L] =
    new FlatMap[({ type L[X] = Either[A, X] })#L] { def name = "either" }
}
trait Semigroup[A] { def name: String }
object Semigroup {
  implicit val forInt: Semigroup[Int] = new Semigroup[Int] { def name = "int" }
  implicit val forString: Semigroup[String] = new Semigroup[String] { def name = "string" }
}

object Lambdaavoidance {
  implicit def toOps[A](a: A): EitherIdOps[A] = new EitherIdOps(a)
  def apply[G[_], B](n: Int)(f: Int => G[B]): G[B] = f(n)
  def reduce[G[_], B](n: Int)(f: Int => G[B])(implicit G: FlatMap[G], B: Semigroup[B]): (G[B], String) =
    (f(n), G.name + " " + B.name)

  def main(args: Array[String]): Unit = {
    println(apply(1)(i => if (i < 3) i.asRight[Int] else i.asLeft[Int]))
    println(apply(5)(i => if (i < 3) i.asLeft[String] else i.toString.asRight[Int]))
    println(reduce(5)(i => if (i < 3) i.asRight[Int] else i.asLeft[Int]))
    val (r, names) = reduce(1)(i => if (i < 3) i.toString.asRight[Int] else i.asLeft[String])
    val typed: Either[Int, String] = r
    println(s"$typed $names")
  }
}
