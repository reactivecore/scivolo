object OverloadPolyResultApply {
  final class Partially[F[_]](private val dummy: Boolean) extends AnyVal {
    def apply[A](items: List[A], n: Int): List[A] = items.take(n)
  }

  def from[F[_], A](n: Int)(make: List[A] => F[A]): F[A] = make(Nil)
  def from[F[_]]: Partially[F] = new Partially[F](true)

  def use[A](items: List[A], n: Int): List[A] = from(items, n)
}
