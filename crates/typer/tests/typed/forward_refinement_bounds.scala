trait N { type F; type G }

object Bounds:
  type L = [F[X] <: Comparable[F[X]]] =>> Int
  def a(x: N { type F >: G <: Int; type G <: Int }) = 1
  def b(x: N { type F >: Int <: G; type G >: Int }) = 2
  def c(x: N { type F >: G <: Int; type G <: Int })(y: x.G): x.F = y
  val l: L[[X] =>> String] = 4
