trait Parallel[M[_]] {
  type F[_]
  def parallel[A](ma: M[A]): F[A]
}

object Parallel {
  type Aux[M[_], F0[_]] = Parallel[M] { type F[x] = F0[x] }
}
