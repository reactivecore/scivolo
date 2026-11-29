object Test {
  trait ZStream[-R, +E, +A]
  object ZStream {
    def empty: ZStream[Any, Nothing, Nothing] = ???
  }

  def fromIterable[R, A](as: Iterable[A], shrinker: A => ZStream[R, Nothing, A] = (_: A) => ZStream.empty): Int = 1
  def pairs[A, B](f: A => (B, List[B]) = (a: A) => (1, Nil)): Int = 2
}
