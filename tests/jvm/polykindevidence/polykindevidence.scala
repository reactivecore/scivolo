trait Monad[F[_]] { def pure[A](a: A): F[A] }
trait Functor[F[_]] { def map[A, B](a: F[A])(f: A => B): F[B] }
trait Pairing[F[_, _]] { def pair[A, B](a: A, b: B): F[A, B] }

/** Context bounds of higher-kinded parameters of polymorphic functions. */
object polykindevidence {
  given Monad[List] { def pure[A](a: A) = List(a, a) }
  given Functor[List] { def map[A, B](a: List[A])(f: A => B) = a.map(f) }
  given Pairing[Tuple2] { def pair[A, B](a: A, b: B) = (a, b) }

  val pure: [F[_]: Monad] => Int => F[Int] = [F[_]: Monad] => (i: Int) => summon[Monad[F]].pure(i)
  val mapped: [F[_]: {Monad as m, Functor as f}] => Int => F[String] =
    [F[_]: {Monad as m, Functor as f}] => (i: Int) => f.map(m.pure(i))(_.toString + "!")
  def pair(f: [F[_, _]: Pairing] => Int => F[Int, String]): (Int, String) = f[Tuple2](5)

  def main(args: Array[String]): Unit = {
    println(pure[List](2))
    println(mapped[List](3))
    println(pair([F[_, _]: Pairing] => (i: Int) => summon[Pairing[F]].pair(i, "s")))
  }
}
