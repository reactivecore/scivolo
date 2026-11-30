final case class W[F[_], T](a: Int, b: Option[F[T]]):
  def m(x: Int): W[F, T] = copy(a = x)
