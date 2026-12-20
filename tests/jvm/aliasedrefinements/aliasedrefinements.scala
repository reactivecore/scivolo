class Laws[M[_], F[_]](val P: Parallel.Aux[M, F])

object Laws {
  def apply[M[_]](implicit ev: Parallel[M]): Laws[M, ev.F] =
    apply[M, ev.F](using ev, implicitly)

  def apply[M[_], F[_]](implicit ev: Parallel.Aux[M, F], D: DummyImplicit): Laws[M, F] =
    new Laws[M, F](ev)
}

object OptionParallel extends Parallel[Option] {
  type F[x] = List[x]
  def parallel[A](ma: Option[A]): List[A] = ma.toList
}

@main def Test(): Unit = {
  implicit val p: Parallel[Option] = OptionParallel
  println(Laws[Option].P.parallel(Some(1)))
}
