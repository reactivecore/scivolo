final class St2[+F[_], +O](val items: List[O])

object Ts2 {
  type Pipe[F[_], -I, +O] = St2[F, I] => St2[F, O]

  def either[F[_], A](over: Long): Pipe[F, A, A] = s => s

  def reorder[F[_], A](over: Long): Pipe[F, A, A] =
    either(over).andThen(s => s)
}
