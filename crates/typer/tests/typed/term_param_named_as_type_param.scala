object TermParamNamedAsTypeParam {
  trait Rep[F[_]] { type R }
  def first[G[_]](G: Rep[G]): G.R = ???
  def pair[F[_]](F0: Rep[F]): F0.R = first(F0)
}
