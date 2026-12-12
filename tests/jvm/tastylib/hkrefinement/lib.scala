object Nest {
  def r(k: Int, r: { type F[K] = List[K] }): Int = k
  def w: { type G[X] <: Seq[X] } = new { type G[X] = List[X] }
}
