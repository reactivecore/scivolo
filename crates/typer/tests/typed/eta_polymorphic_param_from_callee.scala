object Test:
  def assertLazy[A, B](f: A => B): Boolean = ???
  def fromEither[E, F](eea: Either[E, F]): Unit = ???
  def pair[K, V](t: (K, V)): (K, Option[V]) = ???

  lazy val result = assertLazy(fromEither)
  val paired = assertLazy(pair)
