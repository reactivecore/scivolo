package pure

trait App[F[_]]:
  def pure[A](a: A): F[A]
given App[List] = new App[List] { def pure[A](a: A): List[A] = List(a) }
implicit class PureOps[A](a: A):
  def pure[F[_]](implicit F: App[F]): F[A] = F.pure(a)

def label[F[_]: App](f: Int => Option[String]): Int => F[Option[String]] = f.andThen(_.pure[F])

def test(): Unit = println(label[List](n => Some(n.toString)).apply(3))
